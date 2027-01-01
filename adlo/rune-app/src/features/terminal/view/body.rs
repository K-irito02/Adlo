//! Terminal search bar and single/split body surface.

use rune::{El, ScrollSpec, TextStyle, col, row, text_input};

use crate::app::state::AppState;
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::i18n::t;
use crate::kit::widgets::{hint, txt};

use super::controls::{input_row, region_actions, terminal_button};
use super::geometry::{
    controls_viewport, host_running, host_search_matches, host_session, host_snapshot, host_tab_id,
    screen_font_size, screen_line_height, search_target_key, terminal_cursor_overlay,
    terminal_selection_color, terminal_style_spans, terminal_styled_row,
};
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
        .on_input_change(|s: &mut AppState, _tx: &mut rune::Tx| {
            dispatch(s, Action::TerminalSearchQueryChanged);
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
    let mut body = col()
        .key(format!("{prefix}-body"))
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .gap(0.0)
        .fill(tokens.terminal_bg);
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
        let screen_focus = screen_key.clone();
        let cursor_screen_key = screen_key.clone();
        let cursor_focus_key = screen_key.clone();
        let center_host = prefix == "center-terminal";
        let press_focus = screen_key.clone();
        let focus_session = active_session
            .map(|session| session.session_id.clone())
            .unwrap_or_default();
        let press_session = focus_session.clone();
        let link_focus_session = focus_session.clone();
        let selection_fill = terminal_selection_color(tokens);
        let mut lines = col()
            .key(screen_key)
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(0.0)
            .padding(8.0)
            .scroll(ScrollSpec::stick_bottom())
            .focusable(true)
            .selection_group(true)
            .freeze_while_selected(true)
            .selection_copy(|selection| {
                let rows: Vec<&str> = selection
                    .texts()
                    .iter()
                    .filter(|part| part.is_selected())
                    .map(|part| part.text().trim_end())
                    .collect();
                (!rows.is_empty()).then(|| rows.join("\n"))
            })
            .on_pressing_change(move |s: &mut AppState, down: bool, tx: &mut rune::Tx| {
                if down {
                    tx.focus(press_focus.clone(), true);
                    if !press_session.is_empty() {
                        dispatch(
                            s,
                            Action::TerminalFocusPane {
                                session_id: press_session.clone(),
                                center: center_host,
                            },
                        );
                    }
                }
            })
            .on_press(move |s: &mut AppState, tx: &mut rune::Tx| {
                tx.focus(screen_focus.clone(), true);
                if !focus_session.is_empty() {
                    dispatch(
                        s,
                        Action::TerminalFocusPane {
                            session_id: focus_session.clone(),
                            center: center_host,
                        },
                    );
                }
            })
            .on_focus_change(move |s: &mut AppState, focused, tx: &mut rune::Tx| {
                dispatch(
                    s,
                    Action::TerminalScreenFocus {
                        key: cursor_focus_key.clone(),
                        focused,
                        clock: tx.clock(),
                    },
                );
            });
        for (index, line) in snapshot
            .scrollback
            .iter()
            .chain(snapshot.lines.iter())
            .enumerate()
        {
            let value = if line.is_empty() {
                " ".to_string()
            } else {
                line.clone()
            };
            let highlights: Vec<rune::TextHighlight> = search_matches
                .iter()
                .enumerate()
                .filter(|(_, matched)| matched.line == index)
                .map(|(match_index, matched)| {
                    let start_byte: usize =
                        line.chars().take(matched.start).map(char::len_utf8).sum();
                    let end_byte: usize = line.chars().take(matched.end).map(char::len_utf8).sum();
                    let current = match_index == search_current;
                    let mut highlight = rune::TextHighlight::new(
                        start_byte..end_byte,
                        if current {
                            tokens.warning.alpha(0.55)
                        } else {
                            tokens.warning_soft
                        },
                    )
                    .mark(true);
                    if current {
                        highlight = highlight.ring(tokens.accent_orange, 1.0);
                    }
                    highlight
                })
                .collect();
            let mut line_el = rune::text(value)
                .key(format!("{prefix}-line-{index}"))
                .selectable(true)
                .selection_color(selection_fill)
                .font(TextStyle::new(screen_font_size(font_size), 400.0).mono())
                .color(tokens.text)
                .w_full()
                .min_h(screen_line_height(font_size));
            let spans = terminal_style_spans(line, terminal_styled_row(snapshot, index), tokens);
            if !spans.is_empty() {
                line_el = line_el.spans(spans);
            }
            if !highlights.is_empty() {
                line_el = line_el.text_highlights(highlights);
            }
            if index >= snapshot.scrollback.len() {
                let links = crate::features::terminal::terminal_url_links(line);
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
            }
            lines = lines.child(line_el);
        }
        if controls_viewport(state, prefix) {
            lines = lines.on_layout(|s: &mut AppState, rect| {
                dispatch(s, Action::TerminalLayoutMeasured { rect });
            });
        }
        let focused = terminal.cursor_focus.as_deref() == Some(cursor_screen_key.as_str());
        let cursor = terminal_cursor_overlay(
            format!("{prefix}-cursor"),
            snapshot,
            focused,
            terminal.cursor_blink_hidden,
            tokens,
            font_size,
        );
        let mut wrap = col()
            .key(format!("{prefix}-screen-wrap"))
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(0.0)
            .child(lines);
        if let Some(cursor) = cursor {
            wrap = wrap.child(cursor);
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
