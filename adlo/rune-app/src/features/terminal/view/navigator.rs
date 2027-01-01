//! Legacy terminal directory navigator (groups, tabs and rename rows).

use std::collections::BTreeMap;

use rune::{El, ScrollSpec, TextStyle, col, el, icon, row, text_input};

use crate::app::state::AppState;
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::i18n::t;
use crate::icons;
use crate::kit::widgets::txt;

use super::super::{TERMINAL_INDEPENDENT_GROUP_ID, shell_display_name};
use super::controls::{
    IconButton, icon_button, navigator_icon_button, selected_workspace_name, terminal_profile_icon,
    workspace_id_by_name, workspace_name_for_cwd,
};

pub(super) fn navigator(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
    let language = state.language;
    let terminal = &state.terminal;
    let default_group = t(language, "terminal.defaultDirectory").to_string();
    let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let panel_ordinals: BTreeMap<String, usize> = terminal
        .panel_sessions()
        .enumerate()
        .map(|(ordinal, session)| (session.session_id.clone(), ordinal))
        .collect();
    groups.entry(default_group.clone()).or_default();
    if let Some(name) = selected_workspace_name(state) {
        groups.entry(name).or_default();
    }
    for (index, session) in terminal.sessions.iter().enumerate() {
        if terminal.is_center_session(&session.session_id)
            || !terminal.is_tab_root(&session.session_id)
        {
            continue;
        }
        let group =
            workspace_name_for_cwd(state, &session.cwd).unwrap_or_else(|| default_group.clone());
        groups.entry(group).or_default().push(index);
    }
    let mut group_order = vec![default_group.clone()];
    for key in groups.keys() {
        if key != &default_group {
            group_order.push(key.clone());
        }
    }

    let mut list = col()
        .key(format!("{prefix}-tabs"))
        .role("tree")
        .label(t(language, "terminal.directory").to_string())
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(1.0)
        .pb(4.0)
        .scroll(ScrollSpec::default());
    let active_id = terminal
        .active_session()
        .map(|session| session.session_id.clone());
    for (group_index, group) in group_order.iter().enumerate() {
        let indices = groups.get(group).cloned().unwrap_or_default();
        let collapsed = terminal.collapsed_groups.contains(group);
        let is_default = group == &default_group;
        let workspace_id = if is_default {
            None
        } else {
            workspace_id_by_name(state, group)
        };
        let is_current = if is_default {
            terminal.navigator_active_workspace.as_deref() == Some(TERMINAL_INDEPENDENT_GROUP_ID)
        } else {
            workspace_id
                .as_deref()
                .is_some_and(|id| terminal.navigator_active_workspace.as_deref() == Some(id))
        };
        let toggle_label = if collapsed {
            t(language, "terminal.expandGroup")
        } else {
            t(language, "terminal.collapseGroup")
        };
        let new_label = t(language, "terminal.newTerminal");
        let new_terminal_label = t(language, "terminal.newTerminal");
        let clear_label = t(language, "terminal.clearGroupTerminals");
        let more_label = t(language, "terminal.moreActions");
        let can_new_here = state.base_url.is_some() && (is_default || workspace_id.is_some());
        let toggle_group = group.clone();
        let click_group = group.clone();
        let click_workspace = workspace_id.clone();
        let context_group = group.clone();
        let context_workspace = workspace_id.clone();
        let clear_workspace = workspace_id.clone();
        let new_workspace = workspace_id.clone();
        let more_key = format!("{prefix}-group-more-{group_index}");
        let more_anchor = more_key.clone();
        let more_group = group.clone();
        let more_workspace_id = workspace_id.clone();
        let more_active = terminal
            .group_menu
            .as_ref()
            .is_some_and(|menu| menu.pointer.is_none() && menu.anchor == more_key);
        let mut header = row()
            .key(format!("{prefix}-group-{group_index}"))
            .w_full()
            .h(34.0)
            .min_h(34.0)
            .items_center()
            .fill(if is_current {
                tokens.hover
            } else {
                rune::Color::TRANSPARENT
            })
            .hover_fill(if is_current {
                tokens.pressed
            } else {
                tokens.hover
            });
        if is_current {
            header = header.child(
                el().key(format!("{prefix}-group-current-{group_index}"))
                    .absolute(0.0, 4.0)
                    .w(3.0)
                    .h(26.0)
                    .radius(2.0)
                    .fill(tokens.text),
            );
        }
        let expand_button = row()
            .key(format!("{prefix}-group-toggle-{group_index}"))
            .role("button")
            .label(toggle_label.to_string())
            .help(toggle_label.to_string())
            .focusable(true)
            .size(22.0, 22.0)
            .items_center()
            .justify_center()
            .radius(2.0)
            .fill(rune::Color::TRANSPARENT)
            .hover_fill(tokens.hover)
            .press_fill(tokens.pressed)
            .hover_group_pointer()
            .child(
                icon(
                    if collapsed {
                        &icons::FOLDER
                    } else {
                        &icons::FOLDER_OPEN
                    },
                    14.0,
                )
                .color(tokens.text_muted)
                .group_color(tokens.text),
            )
            .on_press(move |s: &mut AppState| {
                dispatch(s, Action::TerminalToggleGroup(toggle_group.clone()));
            });
        header = header.child(
            row()
                .w(28.0)
                .h(34.0)
                .min_h(34.0)
                .items_center()
                .justify_center()
                .child(expand_button),
        );
        let clear_key = format!("{prefix}-group-clear-{group_index}");
        let new_key = format!("{prefix}-group-new-{group_index}");
        let mut namezone = row()
            .key(format!("{prefix}-group-name-{group_index}"))
            .role("button")
            .label(group.clone())
            .focusable(true)
            .grow(1.0)
            .min_w(0.0)
            .h(34.0)
            .min_h(34.0)
            .gap(4.0)
            .items_center()
            .pr(12.0)
            .hover_group_pointer()
            .on_press(move |s: &mut AppState| {
                dispatch(
                    s,
                    Action::TerminalClickGroupHeader {
                        group: click_group.clone(),
                        workspace_id: click_workspace.clone(),
                    },
                );
            })
            .on_secondary_press(
                move |s: &mut AppState, press: rune::PointerPress, _tx: &mut rune::Tx| {
                    dispatch(
                        s,
                        Action::TerminalOpenGroupContextMenu {
                            group: context_group.clone(),
                            workspace_id: context_workspace.clone(),
                            x: press.x,
                            y: press.y,
                        },
                    );
                },
            )
            .child(
                txt(
                    group.clone(),
                    tokens.text,
                    12.0,
                    if is_current { 600.0 } else { 500.0 },
                )
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
            )
            .child(
                txt(indices.len().to_string(), tokens.text_muted, 12.0, 600.0)
                    .group_opacity(1.0, 0.0),
            );
        let mask = if tokens.dark {
            rune::Color::BLACK
        } else {
            rune::Color::WHITE
        };
        namezone = namezone.child(
            el().absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .linear_gradient(
                    std::f32::consts::FRAC_PI_2,
                    [(0.0, mask.alpha(0.0)), (0.6, mask), (1.0, mask)],
                )
                .group_opacity(0.0, 1.0),
        );
        let actions = row()
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .pr(8.0)
            .items_center()
            .justify_end()
            .gap(2.0)
            .group_opacity(0.0, 1.0)
            .child(
                navigator_icon_button(
                    tokens,
                    clear_key,
                    &icons::TRASH,
                    clear_label,
                    22.0,
                    12.0,
                    tokens.text_secondary,
                    false,
                )
                .on_press(move |s: &mut AppState| {
                    dispatch(s, Action::TerminalCloseGroup(clear_workspace.clone()));
                }),
            )
            .child(
                navigator_icon_button(
                    tokens,
                    new_key,
                    &icons::PLUS,
                    new_label,
                    22.0,
                    12.0,
                    tokens.text_secondary,
                    false,
                )
                .on_press(move |s: &mut AppState| {
                    dispatch(s, Action::TerminalNewSessionInGroup(new_workspace.clone()));
                }),
            )
            .child(
                navigator_icon_button(
                    tokens,
                    more_key.clone(),
                    &icons::MORE_VERTICAL,
                    more_label,
                    22.0,
                    12.0,
                    tokens.text_secondary,
                    more_active,
                )
                .on_press(move |s: &mut AppState| {
                    dispatch(
                        s,
                        Action::TerminalOpenGroupMenu {
                            group: more_group.clone(),
                            workspace_id: more_workspace_id.clone(),
                            anchor: more_anchor.clone(),
                        },
                    );
                }),
            );
        namezone = namezone.child(actions);
        header = header.child(namezone);
        let mut entry = col()
            .key(format!("{prefix}-group-entry-{group_index}"))
            .w_full()
            .gap(0.0)
            .child(header);
        if !collapsed {
            let empty = indices.is_empty();
            let tree_height = if empty {
                28.0
            } else {
                indices.len() as f32 * 28.0 + indices.len().saturating_sub(1) as f32
            };
            let guide = if tokens.dark {
                rune::Color::srgb(0xffffff)
            } else {
                rune::Color::srgb(0x222222)
            }
            .alpha(0.14 * 0.78);
            let mut tree = col()
                .key(format!("{prefix}-group-tree-{group_index}"))
                .w_full()
                .h(tree_height)
                .min_h(tree_height)
                .gap(1.0)
                .child(
                    el().key(format!("{prefix}-group-tree-line-{group_index}"))
                        .absolute(13.0, 0.0)
                        .w(1.0)
                        .h(tree_height)
                        .fill(guide),
                );
            for index in indices.iter().copied() {
                let session = &terminal.sessions[index];
                let panel_index = panel_ordinals
                    .get(&session.session_id)
                    .copied()
                    .unwrap_or(index);
                let active = active_id.as_deref() == Some(session.session_id.as_str());
                let label = terminal
                    .session_label(&session.session_id)
                    .unwrap_or_else(|| shell_display_name(&session.shell));
                let select_id = session.session_id.clone();
                let close_id = session.session_id.clone();
                let rename_id = session.session_id.clone();
                let menu_id = session.session_id.clone();
                let center_id = session.session_id.clone();
                let rename_input_key = format!("{prefix}-rename-input");
                if terminal.renaming_session_id.as_deref() == Some(session.session_id.as_str()) {
                    let rename_input =
                        text_input(&terminal.rename_input, TextStyle::new(13.0, 400.0))
                            .key(format!("{prefix}-rename-input"))
                            .label(t(language, "terminal.rename").to_string())
                            .w_full()
                            .grow(1.0)
                            .min_w(0.0)
                            .h(24.0)
                            .min_h(24.0)
                            .px(6.0)
                            .py(2.0)
                            .radius(2.0)
                            .fill(tokens.surface)
                            .border(1.0, tokens.border)
                            .color(tokens.text)
                            .on_edit(|s: &mut AppState| &mut s.terminal.rename_input)
                            .on_submit(|s: &mut AppState, _tx: &mut rune::Tx| {
                                dispatch(s, Action::TerminalRenameSubmit);
                            })
                            .on_key(
                                |s: &mut AppState, event: &rune::KeyEvent, _tx: &mut rune::Tx| {
                                    if event.key == rune::Key::Escape {
                                        dispatch(s, Action::TerminalRenameCancel);
                                        true
                                    } else {
                                        false
                                    }
                                },
                            );
                    tree = tree.child(
                        row()
                            .key(format!("{prefix}-tab-{panel_index}"))
                            .role("tab")
                            .label(t(language, "terminal.rename").to_string())
                            .a11y_selected(active)
                            .w_full()
                            .h(28.0)
                            .min_h(28.0)
                            .pl(14.0)
                            .pr(8.0)
                            .items_center()
                            .child(rename_input),
                    );
                } else {
                    let center_key = format!("{prefix}-tab-center-{panel_index}");
                    let close_key = format!("{prefix}-tab-close-{panel_index}");
                    let actions_key = format!("{prefix}-tab-actions-{panel_index}");
                    let active_fill = if active {
                        tokens.pressed
                    } else {
                        rune::Color::TRANSPARENT
                    };
                    let hover_fill = if active { tokens.pressed } else { tokens.hover };
                    tree = tree.child(
                        row()
                            .key(format!("{prefix}-tab-{panel_index}"))
                            .role("tab")
                            .label(label.clone())
                            .help(t(language, "terminal.renameHint").to_string())
                            .a11y_selected(active)
                            .focusable(true)
                            .w_full()
                            .h(28.0)
                            .min_h(28.0)
                            .pl(18.0)
                            .pr(12.0)
                            .gap(6.0)
                            .items_center()
                            .fill(active_fill)
                            .hover_fill(hover_fill)
                            .hover_group_pointer()
                            .child(
                                icon(terminal_profile_icon(&session.shell), 14.0)
                                    .color(tokens.text),
                            )
                            .child(
                                txt(label, tokens.text, 12.0, 400.0)
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .truncate(),
                            )
                            .child(
                                row()
                                    .key(actions_key)
                                    .absolute(0.0, 0.0)
                                    .w_full()
                                    .h_full()
                                    .pr(6.0)
                                    .items_center()
                                    .justify_end()
                                    .gap(2.0)
                                    .group_opacity(0.0, 1.0)
                                    .child(
                                        navigator_icon_button(
                                            tokens,
                                            center_key,
                                            &icons::ARROW_UP_LEFT,
                                            t(language, "terminal.centerTabShow"),
                                            16.0,
                                            12.0,
                                            tokens.text_muted,
                                            false,
                                        )
                                        .on_press(
                                            move |s: &mut AppState| {
                                                dispatch(
                                                    s,
                                                    Action::TerminalMoveSessionToCenter(
                                                        center_id.clone(),
                                                    ),
                                                );
                                            },
                                        ),
                                    )
                                    .child(
                                        navigator_icon_button(
                                            tokens,
                                            close_key,
                                            &icons::CLOSE,
                                            t(language, "workspace.close"),
                                            16.0,
                                            12.0,
                                            tokens.text_muted,
                                            false,
                                        )
                                        .on_press(
                                            move |s: &mut AppState| {
                                                dispatch(
                                                    s,
                                                    Action::TerminalCloseSession(close_id.clone()),
                                                );
                                            },
                                        ),
                                    ),
                            )
                            .on_press(move |s: &mut AppState| {
                                dispatch(s, Action::TerminalSelectSession(select_id.clone()));
                            })
                            .on_secondary_press(
                                move |s: &mut AppState,
                                      press: rune::PointerPress,
                                      _tx: &mut rune::Tx| {
                                    dispatch(
                                        s,
                                        Action::TerminalOpenTabMenu {
                                            session_id: menu_id.clone(),
                                            x: press.x,
                                            y: press.y,
                                        },
                                    );
                                },
                            )
                            .on_double_press(move |s: &mut AppState, tx: &mut rune::Tx| {
                                dispatch(s, Action::TerminalBeginRename(rename_id.clone()));
                                tx.focus(rename_input_key.clone(), true);
                                tx.select_all_text(rename_input_key.clone());
                            }),
                    );
                }
            }
            if empty {
                let create_workspace_id = workspace_id.clone();
                tree = tree.child(
                    row()
                        .key(format!("{prefix}-group-empty-{group_index}"))
                        .role("button")
                        .label(new_terminal_label.to_string())
                        .focusable(can_new_here)
                        .disabled(!can_new_here)
                        .w_full()
                        .h(28.0)
                        .min_h(28.0)
                        .pl(14.0)
                        .pr(4.0)
                        .py(2.0)
                        .gap(4.0)
                        .items_center()
                        .fill(rune::Color::TRANSPARENT)
                        .hover_fill(tokens.hover)
                        .hover_group_pointer()
                        .opacity(if can_new_here { 1.0 } else { 0.45 })
                        .child(
                            icon(&icons::PLUS, 12.0)
                                .ml(6.0)
                                .color(tokens.text_secondary)
                                .group_color(tokens.text),
                        )
                        .child(
                            txt(new_terminal_label, tokens.text_secondary, 12.0, 400.0)
                                .group_color(tokens.text),
                        )
                        .on_press(move |s: &mut AppState| {
                            dispatch(
                                s,
                                Action::TerminalNewSessionInGroup(create_workspace_id.clone()),
                            );
                        }),
                );
            }
            entry = entry.child(tree);
        }
        list = list.child(entry);
    }

    let expand_label = t(language, "terminal.expandAll");
    let expand_pending = t(language, "terminal.expandPending");
    let directory_label = t(language, "terminal.directory");
    let clear_label = t(language, "terminal.clearAll");
    col()
        .key(format!("{prefix}-navigator"))
        .role("navigation")
        .label(directory_label.to_string())
        .w(180.0)
        .min_w(180.0)
        .h_full()
        .min_h(0.0)
        .gap(0.0)
        .border_sides([0.0, 0.0, 0.0, 1.0], tokens.border_subtle)
        .fill(tokens.bg)
        .child(
            row()
                .key(format!("{prefix}-navigator-header"))
                .w_full()
                .h(34.0)
                .min_h(34.0)
                .px(6.0)
                .gap(4.0)
                .items_center()
                .child(icon_button(
                    tokens,
                    IconButton {
                        key: &format!("{prefix}-expand-all"),
                        glyph: &icons::PANELS_EXPAND,
                        label: expand_label,
                        help: expand_pending,
                        enabled: false,
                        active: false,
                        size: 24.0,
                    },
                    |_s: &mut AppState| {},
                ))
                .child(
                    txt(directory_label, tokens.text, 12.0, 600.0)
                        .key(format!("{prefix}-navigator-title")),
                )
                .child(el().grow(1.0))
                .child(
                    txt(
                        terminal.panel_sessions().count().to_string(),
                        tokens.text_secondary,
                        11.0,
                        400.0,
                    )
                    .key(format!("{prefix}-navigator-count")),
                ),
        )
        .child(
            row()
                .key(format!("{prefix}-navigator-subheader"))
                .w_full()
                .h(33.0)
                .min_h(33.0)
                .px(6.0)
                .gap(4.0)
                .items_center()
                .child(icon_button(
                    tokens,
                    IconButton {
                        key: &format!("{prefix}-navigator-mode"),
                        glyph: &icons::TERMINAL,
                        label: directory_label,
                        help: directory_label,
                        enabled: false,
                        active: true,
                        size: 24.0,
                    },
                    |_s: &mut AppState| {},
                ))
                .child(el().grow(1.0))
                .child(icon_button(
                    tokens,
                    IconButton {
                        key: &format!("{prefix}-clear-all"),
                        glyph: &icons::TRASH,
                        label: clear_label,
                        help: clear_label,
                        enabled: terminal.has_panel_sessions(),
                        active: false,
                        size: 24.0,
                    },
                    |s: &mut AppState| dispatch(s, Action::TerminalCloseAll),
                )),
        )
        .child(list)
}
