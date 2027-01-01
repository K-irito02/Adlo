//! Directory-group context menu and default-profile submenu.

use rune::{El, col, el, icon, row};

use crate::app::state::AppState;
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::i18n::t;
use crate::icons;
use crate::kit::widgets::txt;

use super::super::shell_display_name;

#[allow(clippy::too_many_arguments)]
pub(super) fn group_menu_row(
    tokens: AdloTokens,
    key: String,
    label: String,
    glyph: Option<&'static rune::Icon>,
    enabled: bool,
    help: Option<String>,
    trailing_arrow: bool,
    trailing_hint: bool,
    checked: Option<bool>,
) -> El {
    let mut item = row()
        .key(key)
        .role(if checked.is_some() {
            "menuitemradio"
        } else {
            "menuitem"
        })
        .label(label.clone())
        .focusable(enabled)
        .aria_disabled(!enabled)
        .h(30.0)
        .min_h(30.0)
        .px(12.0)
        .gap(8.0)
        .items_center()
        .radius(2.0)
        .fill(rune::Color::TRANSPARENT)
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .layer_opacity(if enabled { 1.0 } else { 0.4 });
    if let Some(help) = help {
        item = item.help(help);
    }
    if let Some(glyph) = glyph {
        item = item.child(icon(glyph, 14.0).color(tokens.text));
    }
    let label_el = txt(label, tokens.text, 12.0, 400.0);
    if checked.is_some() {
        item = item.child(label_el.grow(1.0).truncate());
    } else {
        item = item.child(label_el);
        if trailing_arrow || trailing_hint {
            item = item.child(el().grow(1.0));
        }
    }
    if trailing_arrow {
        item = item.child(icon(&icons::CHEVRON_RIGHT, 12.0).color(tokens.text_muted));
    }
    if trailing_hint {
        item = item.child(
            el().w(16.0)
                .h(16.0)
                .mr(-8.0)
                .items_center()
                .justify_center()
                .child(txt("!", tokens.text_muted, 11.0, 600.0)),
        );
    }
    if let Some(checked) = checked {
        item = item.a11y_selected(checked).child(txt(
            if checked { "✓" } else { "" },
            tokens.text,
            12.0,
            600.0,
        ));
    }
    item
}

pub(super) fn group_menu(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
    let language = state.language;
    let Some(menu) = state.terminal.group_menu.as_ref() else {
        return col();
    };
    let is_default_group = menu.workspace_id.is_none();
    let group_name = menu.group.clone();
    let workspace_id = menu.workspace_id.clone();
    let current_profile = state
        .terminal
        .effective_group_profile(workspace_id.as_deref());
    let current_label = state
        .terminal
        .profile_choices()
        .into_iter()
        .find(|(id, _)| id == &current_profile)
        .map(|(_, label)| label)
        .unwrap_or_else(|| shell_display_name(&current_profile));
    let default_label = crate::i18n::format_t(
        language,
        "terminal.defaultProfile",
        &[("profile", &current_label)],
    );
    let remove_hint = t(language, "terminal.removeFromWorkspaceHint").to_string();
    let remove_workspace_id = workspace_id.clone().unwrap_or_default();
    let default_key = format!("{prefix}-group-menu-default");
    let submenu_open = menu.default_submenu_open;
    let mut main = col()
        .key(format!("{prefix}-group-menu"))
        .role("menu")
        .label(t(language, "terminal.moreActions").to_string())
        .min_w(176.0)
        .padding(4.0)
        .gap(0.0)
        .radius(6.0)
        .fill(tokens.card)
        .border(1.0, tokens.border)
        .shadow(10.0, 15.0, rune::Color::BLACK.alpha(0.35));
    main = if let Some((x, y)) = menu.pointer {
        main.anchored_rect(
            [x + 4.0, y, 0.0, 0.0],
            rune::Side::Bottom,
            rune::Align::Start,
            0.0,
        )
    } else {
        main.anchored(
            menu.anchor.clone(),
            rune::Side::Right,
            rune::Align::Start,
            4.0,
        )
    };
    if !is_default_group {
        main = main
            .child(
                group_menu_row(
                    tokens,
                    format!("{prefix}-group-menu-remove"),
                    t(language, "terminal.removeFromWorkspace").to_string(),
                    Some(&icons::EYE_OFF),
                    true,
                    Some(remove_hint),
                    false,
                    true,
                    None,
                )
                .on_press(move |s: &mut AppState| {
                    if !remove_workspace_id.is_empty() {
                        dispatch(
                            s,
                            Action::WorkspaceRemoveRequested {
                                id: remove_workspace_id.clone(),
                            },
                        );
                    }
                }),
            )
            .child(
                row()
                    .w_full()
                    .h(1.0)
                    .mx(4.0)
                    .my(4.0)
                    .fill(tokens.border_subtle),
            );
    }
    let clear_key = format!("{prefix}-group-menu-clear");
    let new_key = format!("{prefix}-group-menu-new");
    let new_workspace_id = workspace_id.clone();
    let can_new = state.base_url.is_some()
        && (is_default_group
            || new_workspace_id.as_ref().is_some_and(|id| {
                state
                    .files
                    .workspaces
                    .iter()
                    .any(|workspace| &workspace.id == id)
                    || state
                        .files
                        .current
                        .as_ref()
                        .is_some_and(|workspace| &workspace.id == id)
            }));
    let clear_item = group_menu_row(
        tokens,
        clear_key,
        t(language, "terminal.clearGroupTerminals").to_string(),
        Some(&icons::TRASH),
        true,
        None,
        false,
        false,
        None,
    )
    .on_press(move |s: &mut AppState| {
        dispatch(s, Action::TerminalCloseGroup(workspace_id.clone()));
    });
    let new_item = group_menu_row(
        tokens,
        new_key,
        t(language, "terminal.newTerminal").to_string(),
        Some(&icons::PLUS),
        can_new,
        None,
        false,
        false,
        None,
    );
    let new_item = if can_new {
        new_item.on_press(move |s: &mut AppState| {
            dispatch(
                s,
                Action::TerminalNewSessionInGroup(new_workspace_id.clone()),
            );
        })
    } else {
        new_item
            .aria_disabled_pressable(true)
            .on_press(|_s: &mut AppState| {})
    };
    main = main.child(clear_item).child(new_item).child(
        group_menu_row(
            tokens,
            default_key.clone(),
            default_label.clone(),
            Some(&icons::TERMINAL),
            true,
            None,
            true,
            false,
            None,
        )
        .on_hover_change(|s: &mut AppState, inside: bool, tx: &mut rune::Tx| {
            if inside {
                dispatch(s, Action::TerminalGroupMenuDefaultHover(true));
            } else {
                dispatch(
                    s,
                    Action::TerminalGroupMenuDefaultLeave {
                        due: tx.clock() + 0.15,
                    },
                );
            }
        })
        .on_press(|s: &mut AppState| {
            dispatch(s, Action::TerminalGroupMenuDefaultHover(true));
        }),
    );
    if submenu_open {
        let default_workspace = menu.workspace_id.clone();
        let mut submenu = col()
            .key(format!("{prefix}-group-menu-profiles"))
            .role("menu")
            .label(default_label)
            .anchored(default_key, rune::Side::Right, rune::Align::Start, 6.0)
            .min_w(120.0)
            .padding(4.0)
            .gap(0.0)
            .radius(6.0)
            .fill(tokens.card)
            .border(1.0, tokens.border)
            .shadow(4.0, 20.0, rune::Color::BLACK.alpha(0.3))
            .on_hover_change(|s: &mut AppState, inside: bool, tx: &mut rune::Tx| {
                if inside {
                    dispatch(s, Action::TerminalGroupMenuDefaultHover(true));
                } else {
                    dispatch(
                        s,
                        Action::TerminalGroupMenuDefaultLeave {
                            due: tx.clock() + 0.15,
                        },
                    );
                }
            });
        for (profile, label) in state.terminal.profile_choices() {
            let checked = profile == current_profile;
            let select_workspace = default_workspace.clone();
            let select_profile = profile.clone();
            submenu = submenu.child(
                group_menu_row(
                    tokens,
                    format!("{prefix}-group-menu-profile-{profile}"),
                    label,
                    None,
                    true,
                    None,
                    false,
                    false,
                    Some(checked),
                )
                .role("menuitemradio")
                .on_press(move |s: &mut AppState| {
                    dispatch(
                        s,
                        Action::TerminalSelectGroupDefaultProfile {
                            workspace_id: select_workspace.clone(),
                            profile: select_profile.clone(),
                        },
                    );
                }),
            );
        }
        main = main.child(submenu);
    }
    let _ = group_name;
    main
}
