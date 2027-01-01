//! Terminal more menu, tab context menu and shell/workspace selector menu.

use rune::{El, col, el, icon, row};

use crate::app::state::AppState;
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::i18n::t;
use crate::icons;
use crate::kit::widgets::{hint, txt};

use super::super::{TERMINAL_FONT_SIZE_DEFAULT, TERMINAL_FONT_SIZE_MAX, TERMINAL_FONT_SIZE_MIN};
use super::geometry::host_session;

#[allow(clippy::too_many_arguments)]
pub(super) fn more_menu_item(
    tokens: AdloTokens,
    key: String,
    label: String,
    checked: Option<bool>,
    trailing: Option<&str>,
    enabled: bool,
    help: Option<String>,
    action: Action,
) -> El {
    let mut item = row()
        .key(key)
        .role(if checked.is_some() {
            "menuitemcheckbox"
        } else {
            "menuitem"
        })
        .label(label.clone())
        .focusable(enabled)
        .aria_disabled(!enabled)
        .w_full()
        .h(28.0)
        .min_h(28.0)
        .px(8.0)
        .gap(6.0)
        .items_center()
        .radius(4.0)
        .fill(rune::Color::TRANSPARENT)
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .layer_opacity(if enabled { 1.0 } else { 0.5 })
        .child(txt(label, tokens.text, 12.0, 400.0).grow(1.0).truncate());
    if let Some(help) = help {
        item = item.help(help);
    }
    if let Some(checked) = checked {
        item = item.a11y_selected(checked).child(txt(
            if checked { "✓" } else { "" },
            tokens.text_secondary,
            12.0,
            600.0,
        ));
    }
    if let Some(marker) = trailing {
        item = item.child(txt(marker, tokens.text_secondary, 12.0, 600.0));
    }
    if enabled {
        item.on_press(move |s: &mut AppState| dispatch(s, action.clone()))
    } else {
        // Keep disabled menu rows as pointer hit targets so a click on a
        // disabled font action does not fall through to the close scrim.
        item.aria_disabled_pressable(true)
            .on_press(|_s: &mut AppState| {})
    }
}

pub(super) fn more_menu(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
    let language = state.language;
    let display = &state.terminal.display;
    let can_restart = host_session(state, prefix).is_some() && !state.terminal.creating;
    let kill_hint = format!(
        "# {}\n{}",
        t(language, "terminal.killProcessHintTitle"),
        t(language, "terminal.killProcessHintBody")
    );
    let mut menu = col()
        .key(format!("{prefix}-more-menu"))
        .role("menu")
        .label(t(language, "terminal.moreActions").to_string())
        .anchored(
            format!("{prefix}-more"),
            rune::Side::Bottom,
            rune::Align::End,
            2.0,
        )
        .w(200.0)
        .padding(5.0)
        .gap(2.0)
        .radius(6.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .shadow(10.0, 15.0, rune::Color::BLACK.alpha(0.35));
    menu = menu
        .child(more_menu_item(
            tokens,
            format!("{prefix}-more-pane-borders"),
            t(language, "terminal.paneBorders").to_string(),
            Some(display.show_pane_borders),
            None,
            true,
            None,
            Action::TerminalTogglePaneBorders,
        ))
        .child(more_menu_item(
            tokens,
            format!("{prefix}-more-active-highlight"),
            t(language, "terminal.activeHighlight").to_string(),
            Some(display.show_active_highlight),
            None,
            true,
            None,
            Action::TerminalToggleActiveHighlight,
        ))
        .child(row().w_full().h(1.0).my(4.0).fill(tokens.border_subtle))
        .child(more_menu_item(
            tokens,
            format!("{prefix}-more-font-increase"),
            t(language, "terminal.fontIncrease").to_string(),
            None,
            None,
            display.font_size < TERMINAL_FONT_SIZE_MAX,
            None,
            Action::TerminalFontIncrease,
        ))
        .child(more_menu_item(
            tokens,
            format!("{prefix}-more-font-decrease"),
            t(language, "terminal.fontDecrease").to_string(),
            None,
            None,
            display.font_size > TERMINAL_FONT_SIZE_MIN,
            None,
            Action::TerminalFontDecrease,
        ))
        .child(more_menu_item(
            tokens,
            format!("{prefix}-more-font-reset"),
            t(language, "terminal.fontReset").to_string(),
            None,
            None,
            display.font_size != TERMINAL_FONT_SIZE_DEFAULT,
            None,
            Action::TerminalFontReset,
        ))
        .child(row().w_full().h(1.0).my(4.0).fill(tokens.border_subtle))
        .child(more_menu_item(
            tokens,
            format!("{prefix}-more-kill"),
            t(language, "terminal.killProcess").to_string(),
            None,
            Some("!"),
            can_restart,
            Some(kill_hint),
            Action::TerminalRestartSessionAt(prefix.to_string()),
        ));
    menu
}

#[allow(clippy::too_many_arguments)]
pub(super) fn tab_menu_item(
    tokens: AdloTokens,
    key: String,
    label: String,
    glyph: &'static rune::Icon,
    enabled: bool,
    help: Option<String>,
    action: Action,
    focus_input: Option<String>,
    danger: bool,
) -> El {
    let color = if danger { tokens.danger } else { tokens.text };
    let mut item = row()
        .key(key)
        .role("menuitem")
        .label(label.clone())
        .focusable(enabled)
        .aria_disabled(!enabled)
        .w_full()
        .h(28.0)
        .min_h(28.0)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .radius(4.0)
        .fill(rune::Color::TRANSPARENT)
        .hover_fill(if danger {
            tokens.danger_soft
        } else {
            tokens.hover
        })
        .press_fill(if danger {
            tokens.danger_soft
        } else {
            tokens.pressed
        })
        .layer_opacity(if enabled { 1.0 } else { 0.5 })
        .child(icon(glyph, 14.0).color(color))
        .child(txt(label, color, 12.0, 400.0).grow(1.0).truncate());
    if let Some(help) = help {
        item = item.help(help);
    }
    if enabled {
        item.on_press(move |s: &mut AppState, tx: &mut rune::Tx| {
            dispatch(s, action.clone());
            if let Some(input) = focus_input.clone() {
                tx.focus(input.clone(), true);
                tx.select_all_text(input);
            }
        })
    } else {
        item.aria_disabled_pressable(true)
            .on_press(|_s: &mut AppState| {})
    }
}

pub(super) fn tab_menu(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
    let language = state.language;
    let Some(menu) = state.terminal.tab_menu.as_ref() else {
        return col();
    };
    let rename_input = format!("{prefix}-rename-input");
    let session_id = menu.session_id.clone();
    col()
        .key(format!("{prefix}-tab-menu"))
        .role("menu")
        .label(t(language, "terminal.moreActions").to_string())
        .anchored_rect(
            [menu.x, menu.y, 0.0, 0.0],
            rune::Side::Bottom,
            rune::Align::Start,
            2.0,
        )
        .w(176.0)
        .padding(4.0)
        .gap(2.0)
        .radius(6.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .shadow(10.0, 15.0, rune::Color::BLACK.alpha(0.35))
        .child(tab_menu_item(
            tokens,
            format!("{prefix}-tab-menu-rename"),
            t(language, "terminal.rename").to_string(),
            &icons::EDIT,
            true,
            None,
            Action::TerminalBeginRename(session_id.clone()),
            Some(rename_input),
            false,
        ))
        .child(tab_menu_item(
            tokens,
            format!("{prefix}-tab-menu-center"),
            t(language, "terminal.centerTabShow").to_string(),
            &icons::ARROW_UP_LEFT,
            true,
            None,
            Action::TerminalMoveSessionToCenter(session_id.clone()),
            None,
            false,
        ))
        .child(row().w_full().h(1.0).my(4.0).fill(tokens.border_subtle))
        .child(tab_menu_item(
            tokens,
            format!("{prefix}-tab-menu-delete"),
            t(language, "terminal.delete").to_string(),
            &icons::TRASH,
            true,
            None,
            Action::TerminalCloseSession(session_id),
            None,
            true,
        ))
}

pub(super) fn selector_menu(
    state: &AppState,
    tokens: AdloTokens,
    prefix: &str,
    x: f32,
    y: f32,
) -> El {
    let language = state.language;
    let default_shell = if cfg!(windows) { "powershell" } else { "sh" };
    let center = prefix == "center-terminal";
    let selected_shell = if center {
        state.terminal.center_effective_profile()
    } else {
        state
            .terminal
            .preferred_shell
            .clone()
            .unwrap_or_else(|| default_shell.to_string())
    };
    let selected_workspace = if center {
        state.terminal.center_workspace_id.as_deref().filter(|id| {
            state
                .files
                .workspaces
                .iter()
                .any(|workspace| workspace.id == *id)
        })
    } else {
        state.terminal.preferred_workspace.as_deref().or_else(|| {
            state
                .files
                .current
                .as_ref()
                .map(|workspace| workspace.id.as_str())
        })
    };
    let mut menu = col()
        .key(format!("{prefix}-shell-menu"))
        .role("menu")
        .label(t(language, "terminal.shellType").to_string())
        .absolute(x, y)
        .w(230.0)
        .padding(5.0)
        .gap(2.0)
        .radius(6.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .shadow(10.0, 15.0, rune::Color::BLACK.alpha(0.35))
        .child(txt(
            t(language, "terminal.shellType"),
            tokens.text_secondary,
            11.0,
            600.0,
        ));
    if let Some(error) = &state.terminal.profiles_error {
        let message =
            if state.terminal.profiles_loaded && state.terminal.available_profiles.is_empty() {
                error.clone()
            } else {
                format!("{}: {error}", t(language, "terminal.profilesFallback"))
            };
        menu = menu.child(row().w_full().px(8.0).py(4.0).child(hint(tokens, message)));
    }
    for (profile, label) in state.terminal.profile_choices() {
        let selected = profile == selected_shell;
        let profile_id = profile.clone();
        let action = if center {
            Action::TerminalSelectCenterShell(profile_id)
        } else {
            Action::TerminalSelectPreferredShell(profile_id)
        };
        menu = menu.child(
            row()
                .key(format!("{prefix}-shell-option-{profile}"))
                .role("menuitem")
                .label(label.clone())
                .focusable(true)
                .w_full()
                .h(28.0)
                .min_h(28.0)
                .px(8.0)
                .gap(6.0)
                .items_center()
                .radius(4.0)
                .fill(if selected {
                    tokens.pressed
                } else {
                    rune::Color::TRANSPARENT
                })
                .hover_fill(tokens.hover)
                .child(txt(
                    label.clone(),
                    tokens.text,
                    12.0,
                    if selected { 600.0 } else { 400.0 },
                ))
                .child(el().grow(1.0))
                .child(txt(
                    if selected { "✓" } else { "" },
                    tokens.text_secondary,
                    12.0,
                    600.0,
                ))
                .on_press(move |s: &mut AppState| dispatch(s, action.clone())),
        );
    }
    menu = menu
        .child(row().w_full().h(1.0).fill(tokens.border_subtle))
        .child(txt(
            t(language, "terminal.workspace"),
            tokens.text_secondary,
            11.0,
            600.0,
        ));
    if state.files.workspaces.is_empty() {
        menu = menu.child(
            row()
                .w_full()
                .h(28.0)
                .px(8.0)
                .items_center()
                .child(hint(tokens, t(language, "terminal.noWorkspaces"))),
        );
    } else {
        for (index, workspace) in state.files.workspaces.iter().enumerate() {
            let selected = selected_workspace == Some(workspace.id.as_str());
            let workspace_id = workspace.id.clone();
            let action = if center {
                Action::TerminalSelectCenterWorkspace(workspace_id)
            } else {
                Action::TerminalSelectPreferredWorkspace(workspace_id)
            };
            menu = menu.child(
                row()
                    .key(format!("{prefix}-workspace-option-{index}"))
                    .role("menuitem")
                    .label(workspace.name.clone())
                    .help(workspace.root_path.clone())
                    .focusable(true)
                    .w_full()
                    .h(28.0)
                    .min_h(28.0)
                    .px(8.0)
                    .gap(6.0)
                    .items_center()
                    .radius(4.0)
                    .fill(if selected {
                        tokens.pressed
                    } else {
                        rune::Color::TRANSPARENT
                    })
                    .hover_fill(tokens.hover)
                    .child(
                        txt(
                            workspace.name.clone(),
                            tokens.text,
                            12.0,
                            if selected { 600.0 } else { 400.0 },
                        )
                        .truncate(),
                    )
                    .child(el().grow(1.0))
                    .child(txt(
                        if selected { "✓" } else { "" },
                        tokens.text_secondary,
                        12.0,
                        600.0,
                    ))
                    .on_press(move |s: &mut AppState| dispatch(s, action.clone())),
            );
        }
    }
    menu
}
