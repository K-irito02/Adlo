//! Add-pane button, keyboard/pointer direction menu and hover tooltip.

use rune::{El, TextStyle, col, icon, row};

use crate::app::state::AppState;
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::i18n::t;
use crate::icons;
use crate::kit::widgets::txt;

use super::geometry::{
    host_session, split_arrow, split_dir_token, split_direction_at, split_shortcut, split_title,
};

pub(super) fn add_pane_key_direction(key: &rune::Key) -> Option<&'static str> {
    match key {
        rune::Key::Up => Some("up"),
        rune::Key::Down => Some("down"),
        rune::Key::Left => Some("left"),
        rune::Key::Right => Some("right"),
        _ => None,
    }
}

pub(super) fn add_pane_button(
    state: &AppState,
    tokens: AdloTokens,
    prefix: &str,
    _center: bool,
) -> El {
    // A split keeps its trigger focusable while the new PTY starts. The menu
    // closes on activation and returns focus here; disabling the button in
    // the same commit would drop that focus to the composer instead.
    let enabled = host_session(state, prefix).is_some()
        && (!state.terminal.creating || state.terminal.split_pending.is_some());
    let menu_open = state.terminal.add_pane_menu_open_for(prefix);
    let label = t(state.language, "terminal.addPane");
    let mut button = row()
        .key(format!("{prefix}-add-pane"))
        .role("button")
        .label(label.to_string())
        .focusable(enabled)
        .disabled(!enabled)
        .size(28.0, 28.0)
        .items_center()
        .justify_center()
        .radius(3.0)
        .fill(if menu_open {
            tokens.pressed
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .layer_opacity(if enabled { 1.0 } else { 0.45 })
        .child(icon(&icons::ADD_TERMINAL, 14.0).color(tokens.text_secondary));
    if enabled {
        let hover_prefix = prefix.to_string();
        button = button.on_pointer_move_local(move |s: &mut AppState, ev, _tx| {
            let direction = split_direction_at(ev.x, ev.y, ev.w, ev.h).to_string();
            let rect = [ev.window_x - ev.x, ev.window_y - ev.y, ev.w, ev.h];
            dispatch(
                s,
                Action::TerminalSetAddPaneHover {
                    prefix: hover_prefix.clone(),
                    direction: Some(direction),
                    rect: Some(rect),
                },
            );
        });
        let press_prefix = prefix.to_string();
        button = button.on_press(move |s: &mut AppState, tx: &mut rune::Tx| {
            let Some(point) = tx.press_point() else {
                dispatch(
                    s,
                    Action::TerminalToggleAddPaneMenu {
                        prefix: press_prefix.clone(),
                    },
                );
                if s.terminal.add_pane_menu_open_for(&press_prefix) {
                    tx.focus(format!("{press_prefix}-add-pane-up"), true);
                }
                return;
            };
            let direction = split_direction_at(point.x, point.y, point.w, point.h).to_string();
            dispatch(
                s,
                Action::TerminalAddPane {
                    prefix: press_prefix.clone(),
                    direction,
                },
            );
        });
    }
    button
}

pub(super) fn add_pane_menu(
    state: &AppState,
    tokens: AdloTokens,
    prefix: &str,
    center: bool,
) -> El {
    let language = state.language;
    let mut menu = col()
        .key(format!("{prefix}-add-pane-menu"))
        .role("menu")
        .label(t(language, "terminal.addPane").to_string())
        .anchored(
            if center {
                format!("{prefix}-toolbar")
            } else {
                format!("{prefix}-add-pane")
            },
            rune::Side::Bottom,
            if center {
                rune::Align::Start
            } else {
                rune::Align::End
            },
            5.0,
        )
        .w(244.0)
        .padding(7.0)
        .gap(2.0)
        .radius(6.0)
        .fill(tokens.card)
        .border(1.0, tokens.border)
        .shadow(10.0, 15.0, rune::Color::BLACK.alpha(0.35));
    for direction in ["up", "down", "left", "right"] {
        let title = split_title(state, direction);
        let shortcut = &split_shortcut(state, direction);
        let item_prefix = prefix.to_string();
        let item_direction = direction.to_string();
        let item = row()
            .key(format!("{prefix}-add-pane-{direction}"))
            .role("menuitem")
            .label(format!("{title} ({shortcut})"))
            .focusable(true)
            .w_full()
            .h(31.0)
            .min_h(31.0)
            .px(8.0)
            .gap(8.0)
            .items_center()
            .radius(2.0)
            .hover_fill(tokens.hover)
            .focus_fill(tokens.hover)
            .child(txt(split_arrow(direction), tokens.text_secondary, 14.0, 400.0).w(18.0))
            .child(txt(title, tokens.text, 12.0, 400.0).grow(1.0).truncate())
            .child(
                row()
                    .h(19.0)
                    .min_h(19.0)
                    .px(6.0)
                    .items_center()
                    .radius(2.0)
                    .border(1.0, tokens.border_subtle)
                    .fill(tokens.surface)
                    .child(
                        rune::text(shortcut.to_string())
                            .font(TextStyle::new(10.0, 400.0).mono())
                            .color(tokens.text_secondary),
                    ),
            )
            .on_press(move |s: &mut AppState, tx: &mut rune::Tx| {
                dispatch(
                    s,
                    Action::TerminalAddPane {
                        prefix: item_prefix.clone(),
                        direction: item_direction.clone(),
                    },
                );
                tx.focus(format!("{item_prefix}-add-pane"), true);
            });
        menu = menu.child(item);
    }
    menu
}

pub(super) fn add_pane_tooltip(state: &AppState, tokens: AdloTokens, prefix: &str) -> Option<El> {
    let (host, direction, _) = state.terminal.add_pane_hover.as_ref()?;
    if host != prefix || state.terminal.add_pane_menu_open_for(prefix) {
        return None;
    }
    let title = split_title(state, direction);
    let shortcut = &split_shortcut(state, direction);
    let token = split_dir_token(state, direction);
    let arrow = split_arrow(direction);
    let compat_bg = if tokens.dark {
        rune::Color::srgb(0x60a5fa).alpha(0.08)
    } else {
        rune::Color::srgb(0x2563eb).alpha(0.08)
    };
    let compat_fg = if tokens.dark {
        rune::Color::srgb(0x6691c6)
    } else {
        rune::Color::srgb(0x3c68ca)
    };
    let plain = |value: &str| {
        rune::text(value.to_string())
            .font(TextStyle::new(12.0, 400.0))
            .color(tokens.text)
    };
    let highlighted = |value: &str| {
        row()
            .h(16.0)
            .min_h(16.0)
            .px(3.0)
            .items_center()
            .radius(0.0)
            .fill(compat_bg)
            .child(
                rune::text(value.to_string())
                    .font(TextStyle::new(12.0, 400.0))
                    .color(compat_fg),
            )
    };
    let mut content = row().h(34.0).min_h(34.0).px(12.0).gap(0.0).items_center();
    if let Some(index) = title.find(token) {
        if index > 0 {
            content = content.child(plain(&title[..index]));
        }
        content = content.child(highlighted(token).mx(2.0));
        let rest = &title[index + token.len()..];
        if !rest.is_empty() {
            content = content.child(plain(rest));
        }
    } else {
        content = content.child(plain(title));
    }
    content = content.child(plain(" · "));
    if let Some(index) = shortcut.find(arrow) {
        if index > 0 {
            content = content.child(plain(&shortcut[..index]));
        }
        content = content.child(highlighted(arrow).ml(2.0));
        let rest = &shortcut[index + arrow.len()..];
        if !rest.is_empty() {
            content = content.child(plain(rest));
        }
    } else {
        content = content.child(plain(shortcut));
    }
    Some(
        content
            .key(format!("{prefix}-add-pane-tooltip"))
            .role("tooltip")
            .label(format!("{title} · {shortcut}"))
            .anchored(
                format!("{prefix}-add-pane"),
                rune::Side::Bottom,
                rune::Align::Center,
                8.0,
            )
            .radius(7.0)
            .max_w(280.0)
            .fill(if tokens.dark {
                rune::Color::srgb(0x2a2d33)
            } else {
                rune::Color::srgb(0xf4f5f8)
            }),
    )
}

pub(super) fn terminal_add_pane_key(
    state: &mut AppState,
    event: &rune::KeyEvent,
    prefix: &str,
    tx: &mut rune::Tx,
) -> bool {
    let button_key = format!("{prefix}-add-pane");
    if state.terminal.add_pane_menu_open_for(prefix) {
        if event.key == rune::Key::Escape {
            dispatch(state, Action::TerminalCloseAddPaneMenu);
            tx.focus(button_key, true);
            return true;
        }
        if matches!(event.key, rune::Key::Up | rune::Key::Down) {
            let keys = ["up", "down", "left", "right"]
                .map(|direction| format!("{prefix}-add-pane-{direction}"));
            let index = tx
                .focused()
                .and_then(|focused| keys.iter().position(|key| key == focused))
                .unwrap_or(0);
            let next = if event.key == rune::Key::Up {
                (index + 3) % 4
            } else {
                (index + 1) % 4
            };
            tx.focus(keys[next].clone(), true);
            return true;
        }
        let activate = event.key == rune::Key::Enter
            || matches!(&event.key, rune::Key::Text(text) if text == " ");
        if activate {
            let direction = tx
                .focused()
                .and_then(|focused| {
                    ["up", "down", "left", "right"]
                        .iter()
                        .find(|direction| *focused == format!("{prefix}-add-pane-{direction}"))
                })
                .copied()
                .unwrap_or("up");
            dispatch(
                state,
                Action::TerminalAddPane {
                    prefix: prefix.to_string(),
                    direction: direction.to_string(),
                },
            );
            tx.focus(button_key, true);
            return true;
        }
        return false;
    }
    if let Some(direction) = add_pane_key_direction(&event.key) {
        let modifier_free =
            !event.mods.alt && !event.mods.shift && !event.mods.ctrl && !event.mods.cmd;
        let button_focused = tx.focused() == Some(button_key.as_str());
        if modifier_free && button_focused {
            dispatch(
                state,
                Action::TerminalAddPane {
                    prefix: prefix.to_string(),
                    direction: direction.to_string(),
                },
            );
            return true;
        }
        let command_id = format!("terminal.split-{direction}");
        let event_raw = crate::features::settings::shortcuts::event_to_keybind(event);
        let binding = crate::features::settings::shortcuts::effective_keybind(
            &state.preferences,
            &command_id,
        );
        let matches_binding = match (
            event_raw
                .as_deref()
                .and_then(crate::features::settings::shortcuts::signature),
            binding
                .as_deref()
                .and_then(crate::features::settings::shortcuts::signature),
        ) {
            (Some(event_signature), Some(bound_signature)) => event_signature == bound_signature,
            _ => false,
        };
        let shortcut = matches_binding && !tx.text_focused();
        if shortcut && host_session(state, prefix).is_some() {
            dispatch(
                state,
                Action::TerminalAddPane {
                    prefix: prefix.to_string(),
                    direction: direction.to_string(),
                },
            );
            return true;
        }
    }
    let activate =
        event.key == rune::Key::Enter || matches!(&event.key, rune::Key::Text(text) if text == " ");
    if activate && tx.focused() == Some(button_key.as_str()) {
        dispatch(
            state,
            Action::TerminalToggleAddPaneMenu {
                prefix: prefix.to_string(),
            },
        );
        if state.terminal.add_pane_menu_open_for(prefix) {
            tx.focus(format!("{prefix}-add-pane-up"), true);
        }
        return true;
    }
    if event.key == rune::Key::Escape
        && state
            .terminal
            .add_pane_hover
            .as_ref()
            .is_some_and(|(host, _, _)| host == prefix)
    {
        dispatch(
            state,
            Action::TerminalSetAddPaneHover {
                prefix: prefix.to_string(),
                direction: None,
                rect: None,
            },
        );
        return true;
    }
    false
}

pub(super) fn terminal_add_pane_pointer_move(
    state: &mut AppState,
    event: &rune::PointerEvent,
    prefix: &str,
) {
    let Some((host, _, rect)) = state.terminal.add_pane_hover.as_ref() else {
        return;
    };
    if host != prefix {
        return;
    }
    let inside = event.window_x >= rect[0]
        && event.window_y >= rect[1]
        && event.window_x <= rect[0] + rect[2]
        && event.window_y <= rect[1] + rect[3];
    if !inside {
        dispatch(
            state,
            Action::TerminalSetAddPaneHover {
                prefix: prefix.to_string(),
                direction: None,
                rect: None,
            },
        );
    }
}

pub(crate) fn terminal_add_pane_pointer_move_any(state: &mut AppState, event: &rune::PointerEvent) {
    let Some((prefix, _, rect)) = state.terminal.add_pane_hover.as_ref() else {
        return;
    };
    let inside = event.window_x >= rect[0]
        && event.window_y >= rect[1]
        && event.window_x <= rect[0] + rect[2]
        && event.window_y <= rect[1] + rect[3];
    if !inside {
        let prefix = prefix.clone();
        dispatch(
            state,
            Action::TerminalSetAddPaneHover {
                prefix,
                direction: None,
                rect: None,
            },
        );
    }
}
