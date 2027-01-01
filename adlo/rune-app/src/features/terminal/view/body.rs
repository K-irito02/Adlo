//! Terminal search bar and single/split body surface.

use rune::{El, ScrollSpec, TextStyle, col, el, row, text_input};

use crate::app::state::AppState;
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::i18n::t;
use crate::kit::widgets::{hint, txt};

use super::controls::{input_row, region_actions, terminal_button};
use super::geometry::{
    controls_viewport, host_running, host_search_matches, host_session, host_snapshot, host_tab_id,
    screen_font_size, screen_line_height, search_target_key, terminal_cursor_cell,
    terminal_cursor_overlay, terminal_line_decorations, terminal_line_text,
    terminal_preedit_overlay, terminal_screen_bg, terminal_screen_fg, terminal_selection_color,
    terminal_style_spans_for, terminal_styled_row,
};
use super::input::{ScreenInteraction, attach_screen_interaction, ime_anchor};
use super::scroll::scrollbar_overlay;
use super::split::split_body;

pub(super) fn search_bar(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
    let language = state.language;
    let terminal = &state.terminal;
    let matches = host_search_matches(state, prefix);
    let count = if terminal.search_input.text.trim().is_empty() {
        String::new()
    } else if matches.is_empty() {
        "0/0".to_string()
    } else {
        format!(
            "{}/{}",
            terminal.search_effective_current_for(&matches) + 1,
            matches.len()
        )
    };
    let input_key = format!("{prefix}-search-input");
    let focus_key = input_key.clone();
    let key_prefix = prefix.to_string();
    let change_prefix = prefix.to_string();
    let input = text_input(&terminal.search_input, TextStyle::new(12.0, 400.0))
        .key(input_key.clone())
        .label(t(language, "terminal.searchLabel").to_string())
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .h(18.0)
        .min_h(18.0)
        .padding(0.0)
        .radius(0.0)
        .fill(rune::Color::TRANSPARENT)
        .border(0.0, rune::Color::TRANSPARENT)
        .color(tokens.text)
        .placeholder(t(language, "terminal.searchPlaceholder"), tokens.text_muted)
        .on_edit(|s: &mut AppState| &mut s.terminal.search_input)
        .on_input_change(move |s: &mut AppState, tx: &mut rune::Tx| {
            dispatch(s, Action::TerminalSearchQueryChanged);
            if let Some(key) = search_target_key(s, &change_prefix) {
                tx.scroll_into_view(key);
            }
        })
        .on_input_key(
            move |s: &mut AppState, event: &rune::KeyEvent, tx: &mut rune::Tx| {
                if event.key == rune::Key::Escape {
                    dispatch(s, Action::TerminalCloseSearch);
                    tx.focus(format!("{key_prefix}-input"), true);
                    true
                } else if event.key == rune::Key::Enter {
                    dispatch(
                        s,
                        Action::TerminalSearchStep {
                            backwards: event.mods.shift,
                        },
                    );
                    if let Some(key) = search_target_key(s, &key_prefix) {
                        tx.scroll_into_view(key);
                    }
                    true
                } else {
                    false
                }
            },
        )
        .on_mount(move |_s: &mut AppState, tx: &mut rune::Tx| {
            tx.focus(focus_key.clone(), true);
        });
    row()
        .key(format!("{prefix}-search"))
        .role("search")
        .label(t(language, "terminal.searchLabel").to_string())
        .pin(Some(8.0), Some(8.0), Some(20.0), None)
        // Rune lays out padding without adding the 1px CSS border; match the
        // legacy content-box inset (border 1px + padding 8px/4px).
        .px(9.0)
        .py(5.0)
        .gap(6.0)
        .items_center()
        .radius(6.0)
        .fill(tokens.bg)
        .border(1.0, tokens.border)
        .child(input)
        .child(
            txt(count, tokens.text_muted, 11.0, 400.0)
                .key(format!("{prefix}-search-count"))
                .font_features([(*b"tnum", 1)])
                .align(rune::Align::End)
                .w(40.0),
        )
}

pub(super) fn body(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
    if let Some(tab_id) = host_tab_id(state, prefix) {
        let panes = state.terminal.pane_ids(&tab_id);
        if panes.len() > 1 {
            return split_body(state, tokens, prefix, &tab_id, &panes);
        }
    }
    let language = state.language;
    let terminal = &state.terminal;
    let active_session = host_session(state, prefix);
    let host_bg = host_snapshot(state, prefix)
        .map(|snapshot| terminal_screen_bg(snapshot, tokens))
        .unwrap_or(tokens.terminal_bg);
    let mut body = col()
        .key(format!("{prefix}-body"))
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .gap(0.0)
        .fill(host_bg);
    if let Some(error) = &terminal.error {
        body = body.child(
            row()
                .key(format!("{prefix}-error"))
                .w_full()
                .px(8.0)
                .py(6.0)
                .gap(6.0)
                .items_center()
                .border_sides([0.0, 0.0, 1.0, 0.0], tokens.border_subtle)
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
    if terminal.creating && active_session.is_none() {
        body = body.child(
            row()
                .key(format!("{prefix}-loading"))
                .w_full()
                .padding(12.0)
                .child(hint(tokens, t(language, "terminal.starting"))),
        );
    } else if active_session.is_none() {
        let mut empty = col()
            .key(format!("{prefix}-empty"))
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(8.0)
            .padding(16.0)
            .items_center()
            .justify_center()
            .child(txt(t(language, "terminal.empty"), tokens.text, 13.0, 500.0))
            .child(hint(
                tokens,
                if state.base_url.is_some() {
                    t(language, "terminal.inputPlaceholder")
                } else {
                    t(language, "terminal.offline")
                },
            ));
        if prefix == "center-terminal" {
            empty = empty.child(terminal_button(
                tokens,
                &format!("{prefix}-new"),
                t(language, "terminal.new"),
                true,
                !terminal.creating && state.base_url.is_some(),
                |s: &mut AppState| dispatch(s, Action::TerminalCenterCreate),
            ));
        }
        body = body.child(empty);
    } else if let Some(snapshot) = host_snapshot(state, prefix) {
        let font_size = terminal.display.font_size;
        let search_active = terminal.search_open_for(prefix);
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
        let screen_key = format!("{prefix}-screen");
        let cursor_screen_key = screen_key.clone();
        let center_host = prefix == "center-terminal";
        let focus_session = active_session
            .map(|session| session.session_id.clone())
            .unwrap_or_default();
        let session_id = focus_session.clone();
        let link_focus_session = focus_session;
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
                .key(format!("{prefix}-line-{index}"))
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
                let link_session = link_focus_session.clone();
                for (range, url) in &links {
                    line_el = line_el.link(rune::Link::new(range.clone(), url.clone()));
                }
                line_el = line_el.link_menu(false).focusable(false).on_link(
                    move |s: &mut AppState, url: &str, tx: &mut rune::Tx| {
                        tx.clear_text_selection();
                        if !link_session.is_empty() {
                            dispatch(
                                s,
                                Action::TerminalFocusPane {
                                    session_id: link_session.clone(),
                                    center: center_host,
                                },
                            );
                        }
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
                session_id: &session_id,
                screen_key: &screen_key,
                center: center_host,
                font_size,
            },
        );
        if controls_viewport(state, prefix) {
            lines = lines.on_layout(|s: &mut AppState, rect| {
                dispatch(s, Action::TerminalLayoutMeasured { rect });
            });
        }
        let focused = terminal.cursor_focus.as_deref() == Some(cursor_screen_key.as_str());
        let scroll = terminal.scroll_metrics_for(&session_id);
        let preedit = terminal.ime_preedit_for(&session_id);
        let cursor = if preedit.is_some() {
            None
        } else {
            terminal_cursor_overlay(
                format!("{prefix}-cursor"),
                snapshot,
                focused,
                terminal.cursor_blink_hidden,
                tokens,
                font_size,
                scroll,
            )
        };
        let mut wrap = col()
            .key(format!("{prefix}-screen-wrap"))
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(0.0)
            .fill(screen_bg)
            .clip_y()
            .child(lines);
        // Kitty image placements anchored to the visible grid.
        let (cell_w, cell_h) = terminal_cursor_cell(font_size);
        let scroll_offset = scroll.map(|metrics| metrics.offset).unwrap_or(0.0);
        for placement in &snapshot.graphics {
            let Some(entry) = terminal.graphics_for(&session_id).iter().find(|entry| {
                entry.placement.id == placement.id
                    && entry.placement.placement_id == placement.placement_id
            }) else {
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
                        "{prefix}-graphic-{}-{}",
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
                format!("{prefix}-ime-preedit"),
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
        if let Some(anchor) = ime_anchor(prefix, snapshot, focused, font_size, scroll) {
            wrap = wrap.child(anchor);
        }
        if let Some(metrics) = scroll
            && let Some(bar) =
                scrollbar_overlay(&format!("{prefix}-scrollbar-{session_id}"), metrics, tokens)
        {
            wrap = wrap.child(bar);
        }
        body = body.child(wrap);
        if terminal.search_open_for(prefix) {
            body = body.child(search_bar(state, tokens, prefix));
        }
        if snapshot.running {
            body = body.child(input_row(state, tokens, prefix));
        } else {
            body = body.child(
                row()
                    .key(format!("{prefix}-exited-hint"))
                    .w_full()
                    .px(8.0)
                    .py(8.0)
                    .border_sides([1.0, 0.0, 0.0, 0.0], tokens.border_subtle)
                    .fill(tokens.bg)
                    .child(hint(tokens, t(language, "terminal.exitedHint"))),
            );
        }
    } else {
        body = body.child(
            row()
                .key(format!("{prefix}-output-loading"))
                .w_full()
                .padding(12.0)
                .child(hint(tokens, t(language, "terminal.loading"))),
        );
        if host_running(state, prefix) {
            body = body.child(input_row(state, tokens, prefix));
        }
    }
    if active_session.is_some() {
        body = body.child(region_actions(state, tokens, prefix));
    }
    if terminal.display.show_active_highlight && active_session.is_some() {
        // The old active-pane frame is an overlay that does not change pane
        // geometry or intercept input; a negative-offset outline matches that.
        body = col()
            .key(format!("{prefix}-active-frame"))
            .w_full()
            .grow(1.0)
            .min_w(0.0)
            .min_h(0.0)
            .gap(0.0)
            .outline(1.0, -1.0, tokens.text)
            .child(body);
    }
    body
}
