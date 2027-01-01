//! Split panes, equal-mode dividers, free-pane handles and split body.

use rune::{El, ScrollSpec, TextStyle, col, el, row};

use crate::app::state::AppState;
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::i18n::t;
use crate::icons;
use crate::kit::widgets::{hint, txt};

use super::super::{PaneDivider, PaneLayoutMode, PaneNode, PaneOrientation, PaneRect};
use super::body::search_bar;
use super::controls::{IconButton, icon_button, input_row};
use super::geometry::{
    controls_viewport, host_search_matches, screen_font_size, screen_line_height,
    terminal_cursor_cell, terminal_cursor_overlay, terminal_line_decorations, terminal_line_text,
    terminal_preedit_overlay, terminal_screen_bg, terminal_screen_fg, terminal_selection_color,
    terminal_style_spans_for, terminal_styled_row,
};
use super::input::{ScreenInteraction, attach_screen_interaction, ime_anchor};
use super::scroll::scrollbar_overlay;

pub(super) fn split_layout_el(
    state: &AppState,
    tokens: AdloTokens,
    prefix: &str,
    tab_id: &str,
    node: &PaneNode,
    grow: f32,
) -> El {
    match node {
        PaneNode::Leaf(session_id) => {
            split_pane_view(state, tokens, prefix, tab_id, session_id).grow(grow)
        }
        PaneNode::Split {
            orientation,
            ratio,
            first,
            second,
        } => {
            let ratio = ratio.clamp(0.1, 0.9);
            let mut container = if *orientation == PaneOrientation::Row {
                row().gap(0.0)
            } else {
                col().gap(0.0)
            }
            .grow(grow)
            .min_w(0.0)
            .min_h(0.0)
            .w_full();
            container = container
                .child(split_layout_el(state, tokens, prefix, tab_id, first, ratio))
                .child(split_layout_el(
                    state,
                    tokens,
                    prefix,
                    tab_id,
                    second,
                    1.0 - ratio,
                ));
            container
        }
    }
}

pub(super) fn split_pane_view(
    state: &AppState,
    tokens: AdloTokens,
    prefix: &str,
    tab_id: &str,
    session_id: &str,
) -> El {
    let language = state.language;
    let terminal = &state.terminal;
    let active = terminal.active_pane_for_tab(tab_id) == session_id;
    let center = prefix == "center-terminal";
    let Some(session) = terminal
        .sessions
        .iter()
        .find(|session| session.session_id == session_id)
    else {
        return col()
            .key(format!("{prefix}-pane-{session_id}-missing"))
            .min_w(0.0)
            .min_h(0.0)
            .fill(tokens.terminal_bg);
    };
    let snapshot = terminal.snapshots.get(session_id);
    let running = snapshot
        .map(|snapshot| snapshot.running)
        .unwrap_or(session.running);
    let pane_bg = snapshot
        .map(|snapshot| terminal_screen_bg(snapshot, tokens))
        .unwrap_or(tokens.terminal_bg);
    let label = terminal
        .session_label(session_id)
        .unwrap_or_else(|| t(language, "terminal.new").to_string());
    let focus_id = session_id.to_string();
    let mut pane = col()
        .key(format!("{prefix}-pane-{session_id}"))
        .role("group")
        .label(label)
        .min_w(0.0)
        .min_h(0.0)
        .gap(0.0)
        .fill(pane_bg)
        .on_press(move |s: &mut AppState| {
            dispatch(
                s,
                Action::TerminalFocusPane {
                    session_id: focus_id.clone(),
                    center,
                },
            );
        })
        .hover_group();
    let maximize_id = session_id.to_string();
    let is_maximized = terminal.maximized_pane.as_deref() == Some(session_id);
    let maximize_label = if is_maximized {
        t(language, "terminal.restoreMaximized")
    } else {
        t(language, "terminal.maximize")
    };
    let close_id = session_id.to_string();
    let close_label = t(language, "workspace.close");
    let maximize_key = format!("{prefix}-pane-{session_id}-maximize");
    let close_key = format!("{prefix}-pane-{session_id}-close");
    let actions = row()
        .key(format!("{prefix}-pane-{session_id}-actions"))
        .w_full()
        .h(22.0)
        .min_h(22.0)
        .px(4.0)
        .items_center()
        .justify_end()
        .on_press(|_s: &mut AppState| {})
        .child(icon_button(
            tokens,
            IconButton {
                key: &maximize_key,
                glyph: if is_maximized {
                    &icons::WINDOW_RESTORE
                } else {
                    &icons::WINDOW_MAXIMIZE
                },
                label: maximize_label,
                help: maximize_label,
                enabled: true,
                active: is_maximized,
                size: 20.0,
            },
            move |s: &mut AppState| {
                dispatch(s, Action::TerminalTogglePaneMaximized(maximize_id.clone()));
            },
        ))
        .child(icon_button(
            tokens,
            IconButton {
                key: &close_key,
                glyph: &icons::CLOSE,
                label: close_label,
                help: close_label,
                enabled: true,
                active: false,
                size: 20.0,
            },
            move |s: &mut AppState| {
                dispatch(s, Action::TerminalClosePane(close_id.clone()));
            },
        ));
    pane = pane.child(actions);
    if active && let Some(error) = &terminal.error {
        pane = pane.child(
            row()
                .key(format!("{prefix}-pane-{session_id}-error"))
                .w_full()
                .px(8.0)
                .py(4.0)
                .child(
                    txt(
                        format!("{}: {error}", t(language, "terminal.error")),
                        tokens.danger,
                        11.0,
                        400.0,
                    )
                    .grow(1.0)
                    .wrap(),
                ),
        );
    }
    if let Some(snapshot) = snapshot {
        let font_size = terminal.display.font_size;
        let search_active = active && terminal.search_open_for(prefix);
        let search_matches = if search_active {
            host_search_matches(state, prefix)
        } else {
            Vec::new()
        };
        let search_current = if search_active {
            terminal.search_effective_current_for(&search_matches)
        } else {
            0
        };
        let screen_key = format!("{prefix}-pane-{session_id}-screen");
        let cursor_screen_key = screen_key.clone();
        let selection_fill = terminal_selection_color(tokens);
        let tracking = snapshot.mouse_tracking;
        let screen_bg = terminal_screen_bg(snapshot, tokens);
        let screen_fg = terminal_screen_fg(snapshot, tokens);
        let mut lines = col()
            .key(screen_key.clone())
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(0.0)
            .padding(8.0)
            .scroll(ScrollSpec::stick_bottom())
            .focusable(true)
            .selection_group(!tracking)
            .freeze_while_selected(!tracking)
            .selection_copy(|selection| {
                let rows: Vec<&str> = selection
                    .texts()
                    .iter()
                    .filter(|part| part.is_selected())
                    .map(|part| part.text().trim_end())
                    .collect();
                (!rows.is_empty()).then(|| rows.join("\n"))
            });
        for (index, line) in snapshot
            .scrollback
            .iter()
            .chain(snapshot.lines.iter())
            .enumerate()
        {
            let styled = terminal_styled_row(snapshot, index);
            let value = terminal_line_text(line, styled);
            let highlights: Vec<rune::TextHighlight> = search_matches
                .iter()
                .enumerate()
                .filter(|(_, matched)| matched.line == index)
                .map(|(match_index, matched)| {
                    let start_byte: usize =
                        line.chars().take(matched.start).map(char::len_utf8).sum();
                    let end_byte: usize = line.chars().take(matched.end).map(char::len_utf8).sum();
                    let current = match_index == search_current;
                    let mut highlight =
                        rune::TextHighlight::new(start_byte..end_byte, selection_fill).mark(true);
                    if current {
                        highlight = highlight.ring(tokens.accent_orange, 1.0);
                    }
                    highlight
                })
                .collect();
            let mut line_el = rune::text(value.clone())
                .key(format!("{prefix}-pane-{session_id}-line-{index}"))
                .selectable(!tracking)
                .selection_color(selection_fill)
                .font(TextStyle::new(screen_font_size(font_size), 400.0).mono())
                .color(screen_fg)
                .w_full()
                .min_h(screen_line_height(font_size));
            let spans = terminal_style_spans_for(&value, styled, tokens, Some(snapshot));
            if !spans.is_empty() {
                line_el = line_el.spans(spans);
            }
            let decorations = terminal_line_decorations(&value, styled, tokens, Some(snapshot));
            if !decorations.strikes.is_empty() {
                line_el = line_el.strikes(decorations.strikes);
            }
            if !decorations.overlines.is_empty() {
                line_el = line_el.overlines(decorations.overlines);
            }
            if !highlights.is_empty() {
                line_el = line_el.text_highlights(highlights);
            }
            let links = crate::features::terminal::terminal_row_links(snapshot, index, line);
            if !links.is_empty() {
                let link_session = session_id.to_string();
                for (range, url) in &links {
                    line_el = line_el.link(rune::Link::new(range.clone(), url.clone()));
                }
                line_el = line_el.link_menu(false).focusable(false).on_link(
                    move |s: &mut AppState, url: &str, tx: &mut rune::Tx| {
                        tx.clear_text_selection();
                        dispatch(
                            s,
                            Action::TerminalFocusPane {
                                session_id: link_session.clone(),
                                center,
                            },
                        );
                        let _ = tx.open_url(url);
                    },
                );
            }
            lines = lines.child(line_el);
        }
        let mut lines = attach_screen_interaction(
            lines,
            snapshot,
            ScreenInteraction {
                session_id,
                screen_key: &screen_key,
                center,
                font_size,
            },
        );
        if controls_viewport(state, prefix) {
            let measured = session_id.to_string();
            lines = lines.on_layout(move |s: &mut AppState, rect| {
                dispatch(
                    s,
                    Action::TerminalPaneLayoutMeasured {
                        session_id: measured.clone(),
                        rect,
                    },
                );
            });
        }
        let focused = state.terminal.cursor_focus.as_deref() == Some(cursor_screen_key.as_str());
        let scroll = state.terminal.scroll_metrics_for(session_id);
        let preedit = state.terminal.ime_preedit_for(session_id);
        let cursor = if preedit.is_some() {
            None
        } else {
            terminal_cursor_overlay(
                format!("{prefix}-pane-{session_id}-cursor"),
                snapshot,
                focused,
                state.terminal.cursor_blink_hidden,
                tokens,
                font_size,
                scroll,
            )
        };
        let mut wrap = col()
            .key(format!("{prefix}-pane-{session_id}-screen-wrap"))
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(0.0)
            .fill(screen_bg)
            .clip_y()
            .child(lines);
        let (cell_w, cell_h) = terminal_cursor_cell(font_size);
        let scroll_offset = scroll.map(|metrics| metrics.offset).unwrap_or(0.0);
        for placement in &snapshot.graphics {
            let Some(entry) = state
                .terminal
                .graphics_for(session_id)
                .iter()
                .find(|entry| {
                    entry.placement.id == placement.id
                        && entry.placement.placement_id == placement.placement_id
                })
            else {
                continue;
            };
            let left = 8.0 + placement.col as f32 * cell_w + placement.x as f32;
            let top = 8.0
                + (snapshot.scrollback.len() + placement.row as usize) as f32 * cell_h
                + placement.y as f32
                - scroll_offset;
            let width = if placement.cols > 0 {
                placement.cols as f32 * cell_w
            } else {
                placement.pixel_width as f32
            };
            let height = if placement.rows > 0 {
                placement.rows as f32 * cell_h
            } else {
                placement.pixel_height as f32
            };
            if width > 0.0 && height > 0.0 {
                wrap = wrap.child(
                    el().key(format!(
                        "{prefix}-pane-{session_id}-graphic-{}-{}",
                        placement.id, placement.placement_id
                    ))
                    .absolute(0.0, 0.0)
                    .live_offset(&rune::Live::new([left, top]))
                    .w(width)
                    .h(height)
                    .pixels(&entry.pixels),
                );
            }
        }
        if let Some(preedit) = preedit
            && let Some(overlay) = terminal_preedit_overlay(
                format!("{prefix}-pane-{session_id}-ime-preedit"),
                snapshot,
                preedit,
                tokens,
                font_size,
                scroll,
            )
        {
            wrap = wrap.child(overlay);
        }
        if let Some(cursor) = cursor {
            wrap = wrap.child(cursor);
        }
        if let Some(anchor) = ime_anchor(
            &format!("{prefix}-pane-{session_id}"),
            snapshot,
            focused,
            font_size,
            scroll,
        ) {
            wrap = wrap.child(anchor);
        }
        if let Some(metrics) = scroll
            && let Some(bar) = scrollbar_overlay(
                &format!("{prefix}-pane-{session_id}-scrollbar"),
                metrics,
                tokens,
            )
        {
            wrap = wrap.child(bar);
        }
        pane = pane.child(wrap);
        if active && running {
            pane = pane.child(input_row(state, tokens, prefix));
        } else if !running {
            pane = pane.child(
                row()
                    .key(format!("{prefix}-pane-{session_id}-exited"))
                    .w_full()
                    .px(8.0)
                    .py(6.0)
                    .fill(tokens.bg)
                    .child(hint(tokens, t(language, "terminal.exitedHint"))),
            );
        }
    } else {
        pane = pane.child(
            row()
                .key(format!("{prefix}-pane-{session_id}-loading"))
                .w_full()
                .grow(1.0)
                .padding(12.0)
                .child(hint(tokens, t(language, "terminal.loading"))),
        );
        if active && running {
            pane = pane.child(input_row(state, tokens, prefix));
        }
    }
    if terminal.display.show_active_highlight && active {
        pane = col()
            .key(format!("{prefix}-pane-{session_id}-active-frame"))
            .w_full()
            .h_full()
            .min_w(0.0)
            .min_h(0.0)
            .gap(0.0)
            .outline(1.0, -1.0, tokens.text)
            .child(pane);
    }
    if state.terminal.add_pane_focus_pending.as_deref() == Some(prefix) {
        let focus_prefix = prefix.to_string();
        pane = pane.on_mount(move |s: &mut AppState, tx: &mut rune::Tx| {
            if s.terminal.add_pane_focus_pending.as_deref() == Some(focus_prefix.as_str()) {
                s.terminal.add_pane_focus_pending = None;
                tx.focus(format!("{focus_prefix}-add-pane"), true);
            }
        });
    }
    pane
}

pub(super) fn split_dividers_overlay(
    state: &AppState,
    tokens: AdloTokens,
    prefix: &str,
    tab_id: &str,
    layout: &PaneNode,
    host_w: f32,
    host_h: f32,
) -> El {
    let mut dividers: Vec<PaneDivider> = Vec::new();
    layout.dividers(PaneRect::FULL, String::new(), &mut dividers);
    let label = t(state.language, "terminal.resizeDivider").to_string();
    let mut overlay = el()
        .key(format!("{prefix}-split-dividers"))
        .absolute(0.0, 0.0)
        .w(host_w)
        .h(host_h);
    for divider in dividers {
        let start_ratio = layout.ratio_at(&divider.path).unwrap_or(divider.ratio);
        let vertical = divider.orientation == PaneOrientation::Row;
        let (left, top, width, height) = if vertical {
            (
                (divider.rect.x + divider.rect.w * divider.ratio).clamp(0.1, 0.9) * host_w - 3.5,
                divider.rect.y * host_h,
                7.0,
                divider.rect.h * host_h,
            )
        } else {
            (
                divider.rect.x * host_w,
                (divider.rect.y + divider.rect.h * divider.ratio).clamp(0.1, 0.9) * host_h - 3.5,
                divider.rect.w * host_w,
                7.0,
            )
        };
        let region_px = if vertical {
            divider.rect.w * host_w
        } else {
            divider.rect.h * host_h
        }
        .max(1.0);
        let path = divider.path.clone();
        let key_path = if path.is_empty() {
            "root".to_string()
        } else {
            path.clone()
        };
        let drag_tab = tab_id.to_string();
        let line = if vertical {
            el().w(1.0).h(height).fill(tokens.border_subtle)
        } else {
            el().w(width).h(1.0).fill(tokens.border_subtle)
        };
        let hover_line = if vertical {
            el().absolute(3.0, 0.0)
                .w(1.0)
                .h(height)
                .fill(tokens.text_secondary)
                .group_opacity(0.0, 1.0)
        } else {
            el().absolute(0.0, 3.0)
                .w(width)
                .h(1.0)
                .fill(tokens.text_secondary)
                .group_opacity(0.0, 1.0)
        };
        let mut strip = if vertical { row() } else { col() };
        strip = strip
            .key(format!("{prefix}-divider-{key_path}"))
            .role("separator")
            .label(label.clone())
            .absolute(left, top)
            .w(width)
            .h(height)
            .items_center()
            .justify_center()
            .hover_group()
            .child(line)
            .child(hover_line)
            .cursor(if vertical {
                rune::Cursor::ResizeEw
            } else {
                rune::Cursor::ResizeNs
            })
            .on_drag(
                move |s: &mut AppState, drag: &mut rune::Drag, _tx: &mut rune::Tx| match drag.phase
                {
                    rune::Phase::Down => drag.data = start_ratio,
                    rune::Phase::Move => {
                        let delta = if vertical { drag.dx } else { drag.dy };
                        let ratio = drag.data + delta / region_px;
                        dispatch(
                            s,
                            Action::TerminalSetSplitRatio {
                                tab_id: drag_tab.clone(),
                                path: path.clone(),
                                ratio,
                            },
                        );
                    }
                    rune::Phase::Up => {
                        dispatch(s, Action::TerminalPersistPaneLayout);
                    }
                },
            );
        overlay = overlay.child(strip);
    }
    overlay
}

pub(super) fn free_drag_handler(
    tab_id: String,
    pane_id: String,
    edge: &'static str,
) -> impl Fn(&mut AppState, &mut rune::Drag, &mut rune::Tx) + 'static {
    move |s: &mut AppState, drag: &mut rune::Drag, _tx: &mut rune::Tx| match drag.phase {
        rune::Phase::Down => dispatch(
            s,
            Action::TerminalFreeDragStart {
                tab_id: tab_id.clone(),
                pane_id: pane_id.clone(),
                edge: edge.to_string(),
            },
        ),
        rune::Phase::Move => dispatch(
            s,
            Action::TerminalFreeDragMove {
                dx: drag.dx,
                dy: drag.dy,
            },
        ),
        rune::Phase::Up => dispatch(s, Action::TerminalFreeDragEnd),
    }
}

pub(super) fn free_pane_handles(
    state: &AppState,
    tokens: AdloTokens,
    prefix: &str,
    tab_id: &str,
    pane_id: &str,
    pane_w: f32,
    pane_h: f32,
) -> El {
    let label = t(state.language, "terminal.freePaneHandle").to_string();
    let mut layer = el()
        .key(format!("{prefix}-pane-{pane_id}-handles"))
        .absolute(0.0, 0.0)
        .w(pane_w)
        .h(pane_h);
    let specs: [(&'static str, f32, f32, f32, f32, rune::Cursor); 8] = [
        (
            "n",
            10.0,
            0.0,
            (pane_w - 20.0).max(0.0),
            5.0,
            rune::Cursor::ResizeNs,
        ),
        (
            "s",
            10.0,
            pane_h - 5.0,
            (pane_w - 20.0).max(0.0),
            5.0,
            rune::Cursor::ResizeNs,
        ),
        (
            "w",
            0.0,
            10.0,
            5.0,
            (pane_h - 20.0).max(0.0),
            rune::Cursor::ResizeEw,
        ),
        (
            "e",
            pane_w - 5.0,
            10.0,
            5.0,
            (pane_h - 20.0).max(0.0),
            rune::Cursor::ResizeEw,
        ),
        ("nw", 0.0, 0.0, 10.0, 10.0, rune::Cursor::ResizeNwse),
        (
            "ne",
            pane_w - 10.0,
            0.0,
            10.0,
            10.0,
            rune::Cursor::ResizeNesw,
        ),
        (
            "sw",
            0.0,
            pane_h - 10.0,
            10.0,
            10.0,
            rune::Cursor::ResizeNesw,
        ),
        (
            "se",
            pane_w - 10.0,
            pane_h - 10.0,
            10.0,
            10.0,
            rune::Cursor::ResizeNwse,
        ),
    ];
    for (edge, left, top, width, height, cursor) in specs {
        if width <= 0.0 || height <= 0.0 {
            continue;
        }
        layer = layer.child(
            el().key(format!("{prefix}-pane-{pane_id}-resize-{edge}"))
                .role("separator")
                .label(label.clone())
                .absolute(left, top)
                .w(width)
                .h(height)
                .fill(rune::Color::TRANSPARENT)
                .cursor(cursor)
                .on_drag(free_drag_handler(
                    tab_id.to_string(),
                    pane_id.to_string(),
                    edge,
                )),
        );
    }
    let move_left = ((pane_w - 28.0) / 2.0).max(0.0);
    layer = layer.child(
        row()
            .key(format!("{prefix}-pane-{pane_id}-move-handle"))
            .role("button")
            .label(label.clone())
            .help(label)
            .absolute(move_left, 4.0)
            .w(28.0)
            .h(12.0)
            .radius(999.0)
            .fill(rune::Color::TRANSPARENT)
            .hover_fill(tokens.text_muted.alpha(0.7))
            .cursor(rune::Cursor::Grab)
            .group_opacity(0.0, 1.0)
            .child(
                el().absolute(4.0, 0.0)
                    .w(20.0)
                    .h(4.0)
                    .radius(999.0)
                    .fill(tokens.text_muted.alpha(0.45)),
            )
            .on_drag(free_drag_handler(
                tab_id.to_string(),
                pane_id.to_string(),
                "move",
            )),
    );
    layer
}

pub(super) fn split_body(
    state: &AppState,
    tokens: AdloTokens,
    prefix: &str,
    tab_id: &str,
    panes: &[String],
) -> El {
    let maximized = state
        .terminal
        .maximized_pane
        .clone()
        .filter(|pane| panes.contains(pane));
    let layout = if let Some(pane) = maximized.as_ref() {
        PaneNode::Leaf(pane.clone())
    } else {
        state
            .terminal
            .tab_layouts
            .get(tab_id)
            .cloned()
            .unwrap_or_else(|| PaneNode::Leaf(panes[0].clone()))
    };
    let mode = state.terminal.layout_mode(tab_id);
    let measured = state.terminal.split_rects.get(tab_id).copied();
    let measured_tab = tab_id.to_string();
    let mut root = col()
        .key(format!("{prefix}-split-root"))
        .w_full()
        .h_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .gap(0.0)
        .on_layout(move |s: &mut AppState, rect| {
            dispatch(
                s,
                Action::TerminalSplitLayoutMeasured {
                    tab_id: measured_tab.clone(),
                    rect,
                },
            );
        });
    if maximized.is_none() && mode == PaneLayoutMode::Free {
        let rects = state.terminal.free_rects_for_tab(tab_id);
        let host_w = measured.map(|rect| rect[2]).unwrap_or(600.0).max(1.0);
        let host_h = measured.map(|rect| rect[3]).unwrap_or(400.0).max(1.0);
        for pane in panes {
            let rect = rects.get(pane).copied().unwrap_or(PaneRect::FULL);
            let left = rect.x * host_w;
            let top = rect.y * host_h;
            let width = (rect.w * host_w).max(0.0);
            let height = (rect.h * host_h).max(0.0);
            let mut pane_el = split_pane_view(state, tokens, prefix, tab_id, pane)
                .w_full()
                .h_full();
            pane_el = pane_el.child(free_pane_handles(
                state, tokens, prefix, tab_id, pane, width, height,
            ));
            // Keep the slot key stable across drag frames so the pointer drag
            // target survives re-rendering. The slot stays anchored at (0,0)
            // and offsets with margins: Rune does not re-apply changed
            // absolute insets to a reused element in place.
            root = root.child(
                el().key(format!("{prefix}-free-slot-{pane}"))
                    .absolute(0.0, 0.0)
                    .ml(left)
                    .mt(top)
                    .w(width)
                    .h(height)
                    .child(pane_el),
            );
        }
    } else {
        root = root.child(split_layout_el(state, tokens, prefix, tab_id, &layout, 1.0));
        if maximized.is_none()
            && mode == PaneLayoutMode::Equal
            && state.terminal.display.show_pane_borders
            && let Some(rect) = measured
            && rect[2] > 1.0
            && rect[3] > 1.0
        {
            root = root.child(split_dividers_overlay(
                state, tokens, prefix, tab_id, &layout, rect[2], rect[3],
            ));
        }
    }
    let mut body = col()
        .key(format!("{prefix}-split-body"))
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .gap(0.0)
        .fill(tokens.terminal_bg)
        .child(root);
    if state.terminal.search_open_for(prefix) {
        body = body.child(search_bar(state, tokens, prefix));
    }
    body
}
