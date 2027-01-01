//! Equal-layout custom card (minimap, swap mode, labels and drag interactions).

use rune::{El, TextStyle, col, el, row, text, text_input};

use crate::app::state::AppState;
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::i18n::t;
use crate::icons;

use super::controls::{IconButton, icon_button, pane_tile_color};
use super::geometry::host_tab_id;

pub(super) fn layout_card_drag_handler(
    pane_id: String,
) -> impl Fn(&mut AppState, &mut rune::Drag, &mut rune::Tx) + 'static {
    move |s: &mut AppState, drag: &mut rune::Drag, _tx: &mut rune::Tx| {
        let (x, y) = (drag.window[0], drag.window[1]);
        match drag.phase {
            rune::Phase::Down => dispatch(
                s,
                Action::TerminalLayoutCardDragStart {
                    pane_id: pane_id.clone(),
                    x,
                    y,
                },
            ),
            rune::Phase::Move => dispatch(s, Action::TerminalLayoutCardDragMove { x, y }),
            rune::Phase::Up => dispatch(s, Action::TerminalLayoutCardDragEnd { x, y }),
        }
    }
}

pub(super) fn layout_card_swap_action(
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
        .help(label.to_string())
        .focusable(enabled)
        .disabled(!enabled)
        .h(26.0)
        .min_h(26.0)
        .px(10.0)
        .items_center()
        .justify_center()
        .radius(0.0)
        .fill(tokens.bg)
        .border(0.0, rune::Color::TRANSPARENT)
        .layer_opacity(if enabled { 1.0 } else { 0.5 })
        .child(
            text(label)
                .font(TextStyle::new(12.0, 500.0).lh(18.0))
                .color(tokens.text)
                .truncate(),
        );
    if enabled {
        button = button
            .hover_fill(tokens.hover)
            .press_fill(tokens.pressed)
            .on_press(handler);
    }
    button
}

pub(super) fn layout_card(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
    let language = state.language;
    let Some(tab_id) = host_tab_id(state, prefix) else {
        return el().key(format!("{prefix}-layout-card-missing"));
    };
    let card = &state.terminal.layout_card;
    let swap_mode = card.swap_mode;
    let panes = state.terminal.pane_ids(&tab_id);
    let rects = state.terminal.free_rects_for_tab(&tab_id);
    let width = if prefix == "center-terminal" {
        220.0
    } else {
        (state.shell.right_width - 8.0).clamp(140.0, 220.0)
    };
    // The legacy card is border-box: 220px outer, 12px padding and a 1px
    // border on each side leave a 194px body. Rune draws borders inside the
    // frame without taking layout space, so reserve the equivalent 1px on
    // each side of the body and of the minimap explicitly.
    let inner_w = (width - 26.0).max(1.0);
    let minimap_h = 136.0;
    let minimap_inner_w = (inner_w - 2.0).max(1.0);
    let minimap_inner_h = minimap_h - 2.0;
    let custom_label = t(language, "terminal.customLayout");
    let focus_key = format!("{prefix}-layout-card");

    let mut header_actions = row().gap(4.0).items_center();
    if !swap_mode {
        header_actions = header_actions.child(icon_button(
            tokens,
            IconButton {
                key: &format!("{prefix}-layout-card-swap"),
                glyph: &icons::SWAP_POSITIONS,
                label: t(language, "terminal.layoutCardSwapMode"),
                help: t(language, "terminal.layoutCardSwapMode"),
                enabled: true,
                active: false,
                size: 20.0,
            },
            |s: &mut AppState| dispatch(s, Action::TerminalLayoutCardEnterSwap),
        ));
    } else {
        header_actions =
            header_actions.child(el().key(format!("{prefix}-layout-card-swap-placeholder")));
    }
    let close_host = prefix.to_string();
    header_actions = header_actions.child(icon_button(
        tokens,
        IconButton {
            key: &format!("{prefix}-layout-card-close"),
            glyph: &icons::CLOSE,
            label: t(language, "workspace.close"),
            help: t(language, "workspace.close"),
            enabled: true,
            active: false,
            size: 20.0,
        },
        move |s: &mut AppState| {
            dispatch(
                s,
                Action::TerminalCloseLayoutCard {
                    prefix: close_host.clone(),
                },
            );
        },
    ));
    let header = row()
        .key(format!("{prefix}-layout-card-header"))
        .w_full()
        .items_center()
        .justify_between()
        .gap(8.0)
        .child(
            text(custom_label)
                .font(TextStyle::new(12.0, 600.0).lh(18.0))
                .color(tokens.text)
                .h(18.0),
        )
        .child(header_actions);

    let measured_prefix = prefix.to_string();
    let mut minimap = el()
        .key(format!("{prefix}-layout-card-minimap"))
        .role("group")
        .label(custom_label.to_string())
        .w_full()
        .h(minimap_h)
        .fill(tokens.bg)
        .border(1.0, tokens.border_subtle)
        .radius(2.0)
        .on_layout(move |s: &mut AppState, rect| {
            dispatch(
                s,
                Action::TerminalLayoutCardMeasured {
                    prefix: measured_prefix.clone(),
                    rect,
                },
            );
        });
    let dragging = card
        .drag
        .as_ref()
        .filter(|drag| drag.active)
        .map(|drag| drag.pane_id.as_str());
    for (index, pane_id) in panes.iter().enumerate() {
        let Some(rect) = rects.get(pane_id).copied() else {
            continue;
        };
        let left = 1.0 + rect.x * minimap_inner_w;
        let top = 1.0 + rect.y * minimap_inner_h;
        let tile_w = (rect.w * minimap_inner_w).max(0.0);
        let tile_h = (rect.h * minimap_inner_h).max(0.0);
        let selected = swap_mode && card.selected.iter().any(|pane| pane == pane_id);
        let active = state.terminal.active_pane_for_tab(&tab_id) == *pane_id;
        let is_dragging = dragging == Some(pane_id.as_str());
        let is_drop_target = card.drop_target.as_deref() == Some(pane_id.as_str());
        let color_index = state
            .terminal
            .pane_colors
            .get(pane_id)
            .copied()
            .unwrap_or(index);
        let label = state
            .terminal
            .pane_labels
            .get(pane_id)
            .cloned()
            .unwrap_or_default();
        let aria = format!("{} {}", custom_label, index + 1);
        let editing = !swap_mode && card.editing.as_deref() == Some(pane_id.as_str());
        let tile_fill = pane_tile_color(color_index, tokens.dark);

        let mut inner = row()
            .key(format!("{prefix}-layout-card-tile-{pane_id}"))
            .role("button")
            .label(aria.clone())
            .a11y_selected(selected || active)
            .focusable(true)
            .w_full()
            .h_full()
            .min_w(0.0)
            .min_h(0.0)
            .items_center()
            .justify_center()
            .radius(2.0)
            .fill(tile_fill)
            .border(
                1.0,
                if is_drop_target || is_dragging || selected || active {
                    tokens.text
                } else {
                    tokens.border_subtle
                },
            )
            .hover_fill(tile_fill);
        if selected {
            inner = inner.outline(2.0, 1.0, tokens.text_secondary);
        }
        if is_drop_target {
            inner = inner.outline(2.0, 1.0, tokens.text);
        }
        let on_color = if tokens.dark {
            rune::Color::WHITE
        } else {
            rune::Color::srgb(0x1f1f1f)
        };
        if editing {
            let input_key = format!("{prefix}-layout-card-label-input");
            let input = text_input(&card.label, TextStyle::new(14.0, 600.0).lh(14.0))
                .key(input_key)
                .label(custom_label.to_string())
                .w_full()
                .h_full()
                .min_h(0.0)
                .padding(0.0)
                .radius(2.0)
                .fill(tokens.card)
                .color(tokens.text)
                .on_edit(|s: &mut AppState| &mut s.terminal.layout_card.label)
                .on_submit(|s: &mut AppState, _tx: &mut rune::Tx| {
                    dispatch(s, Action::TerminalLayoutCardCommitLabel);
                })
                .on_key(
                    |s: &mut AppState, event: &rune::KeyEvent, _tx: &mut rune::Tx| {
                        if event.key == rune::Key::Escape {
                            dispatch(s, Action::TerminalLayoutCardCancelLabel);
                            true
                        } else {
                            false
                        }
                    },
                );
            inner = inner.child(input);
        } else if !label.is_empty() {
            inner = inner.child(
                text(label)
                    .font(TextStyle::new(14.0, 600.0).lh(14.0))
                    .color(on_color),
            );
        }

        let click_pane = pane_id.clone();
        inner = inner.on_press(move |s: &mut AppState| {
            dispatch(
                s,
                Action::TerminalLayoutCardClick {
                    pane_id: click_pane.clone(),
                },
            );
        });
        if !swap_mode {
            let edit_pane = pane_id.clone();
            let focus_input = format!("{prefix}-layout-card-label-input");
            inner = inner.on_double_press(move |s: &mut AppState, tx: &mut rune::Tx| {
                dispatch(
                    s,
                    Action::TerminalLayoutCardBeginLabel {
                        pane_id: edit_pane.clone(),
                    },
                );
                tx.focus(focus_input.clone(), true);
                tx.select_all_text(focus_input.clone());
            });
        }
        let drag_pane = pane_id.clone();
        inner = inner.on_drag(layout_card_drag_handler(drag_pane));

        let tile = el()
            .key(format!(
                "{prefix}-layout-card-tile-slot-{pane_id}-{left:.2}-{top:.2}-{tile_w:.2}-{tile_h:.2}"
            ))
            .absolute(left, top)
            .w(tile_w)
            .h(tile_h)
            .padding(2.0)
            .child(inner);
        minimap = minimap.child(tile);
    }

    let hint_text = t(
        language,
        if swap_mode {
            "terminal.layoutCardSwapHint"
        } else {
            "terminal.layoutCardAnnotateHint"
        },
    );
    let hint = text(hint_text)
        .font(TextStyle::new(12.0, 400.0).lh(16.5))
        .color(tokens.text_muted)
        .w_full()
        .wrap();
    let mut body = col()
        .key(format!("{prefix}-layout-card-body"))
        .w_full()
        .px(1.0)
        .gap(8.0)
        .child(header)
        .child(minimap)
        .child(hint);
    if swap_mode {
        let mut actions = row()
            .key(format!("{prefix}-layout-card-actions"))
            .w_full()
            .gap(8.0)
            .items_center();
        let confirm_enabled = card.selected.len() == 2;
        actions = actions.child(
            layout_card_swap_action(
                tokens,
                &format!("{prefix}-layout-card-confirm"),
                t(language, "terminal.layoutCardSwapConfirm"),
                confirm_enabled,
                |s: &mut AppState| dispatch(s, Action::TerminalLayoutCardConfirmSwap),
            )
            .grow(1.0)
            .min_w(0.0),
        );
        actions = actions.child(
            layout_card_swap_action(
                tokens,
                &format!("{prefix}-layout-card-revert"),
                t(language, "terminal.layoutCardSwapRevert"),
                !card.history.is_empty(),
                |s: &mut AppState| dispatch(s, Action::TerminalLayoutCardRevertSwap),
            )
            .grow(1.0)
            .min_w(0.0),
        );
        let cancel_host = prefix.to_string();
        actions = actions.child(
            layout_card_swap_action(
                tokens,
                &format!("{prefix}-layout-card-cancel"),
                t(language, "terminal.layoutCardSwapCancel"),
                true,
                move |s: &mut AppState| {
                    let _ = &cancel_host;
                    dispatch(s, Action::TerminalLayoutCardExitSwap);
                },
            )
            .grow(1.0)
            .min_w(0.0),
        );
        body = body.child(actions);
    }

    let mut card_el = col()
        .key(focus_key.clone())
        .role("dialog")
        .label(custom_label.to_string())
        .focusable(true)
        .focus_ring(0.0, 0.0, rune::Color::TRANSPARENT)
        .w(width)
        .px(12.0)
        .py(13.0)
        .gap(0.0)
        .radius(6.0)
        .fill(tokens.card)
        .border(1.0, tokens.border)
        .shadow(
            12.0,
            24.0,
            rune::Color::BLACK.alpha(if tokens.dark { 0.45 } else { 0.18 }),
        )
        .anchored(
            format!("{prefix}-toolbar"),
            rune::Side::Bottom,
            if prefix == "center-terminal" {
                rune::Align::Start
            } else {
                rune::Align::End
            },
            3.0,
        )
        .anchored_margin(0.0)
        .child(body);
    let mount_key = focus_key;
    card_el = card_el.on_mount(move |_s: &mut AppState, tx: &mut rune::Tx| {
        tx.focus(mount_key.clone(), true);
    });
    let close_prefix = prefix.to_string();
    card_el = card_el.on_key_preview(
        move |s: &mut AppState, event: &rune::KeyEvent, _tx: &mut rune::Tx| {
            if event.key == rune::Key::Escape {
                if s.terminal.layout_card.editing.is_some() {
                    dispatch(s, Action::TerminalLayoutCardCancelLabel);
                } else {
                    dispatch(
                        s,
                        Action::TerminalCloseLayoutCard {
                            prefix: close_prefix.clone(),
                        },
                    );
                }
                true
            } else {
                false
            }
        },
    );
    card_el
}

pub(super) fn layout_card_scrim(prefix: &str) -> El {
    let host = prefix.to_string();
    el().key(format!("{prefix}-layout-card-scrim"))
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(move |s: &mut AppState| {
            dispatch(
                s,
                Action::TerminalCloseLayoutCard {
                    prefix: host.clone(),
                },
            );
        })
}
