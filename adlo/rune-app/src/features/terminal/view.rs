//! R4b terminal hosts aligned to the legacy TerminalPanel baseline. The right
//! panel owns a 180px terminal directory and a 41px context toolbar; the center
//! host has a 31px toolbar and shares the active real PTY session. Split panes,
//! profile detection and full VT rendering remain later terminal slices.

use std::collections::BTreeMap;

use adlo_protocol::{
    TerminalColor, TerminalCursorStyle, TerminalSessionInfo, TerminalSnapshot, TerminalStyledLine,
};
use rune::{El, ScrollSpec, TextStyle, col, el, icon, row, text, text_input};

use crate::app::state::{AppState, CenterTabKind, Screen, ToolId};
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::i18n::t;
use crate::icons;
use crate::kit::widgets::{hint, txt};

use super::{
    PaneDivider, PaneLayoutMode, PaneNode, PaneOrientation, PaneRect, TERMINAL_FONT_SIZE_DEFAULT,
    TERMINAL_FONT_SIZE_MAX, TERMINAL_FONT_SIZE_MIN, center_session_id, shell_display_name,
};

const TERMINAL_PADDING: f32 = 8.0;
const TERMINAL_CELL_WIDTH: f32 = 6.9;
const TERMINAL_CELL_HEIGHT: f32 = 16.0;

fn controls_viewport(state: &AppState, prefix: &str) -> bool {
    let center_visible = state.screen == Screen::Shell
        && !state.terminal.center_chooser_open
        && state
            .shell
            .active_center_tab()
            .is_some_and(|tab| tab.kind == CenterTabKind::Terminal);
    if prefix == "center-terminal" {
        center_visible
    } else {
        state.screen == Screen::Shell
            && !center_visible
            && state.shell.active_tool == ToolId::Terminal
    }
}

/// The terminal host that currently owns keyboard/focus chrome (center terminal
/// wins over the right panel when both are visible).
pub fn active_host(state: &AppState) -> Option<&'static str> {
    if controls_viewport(state, "center-terminal") {
        Some("center-terminal")
    } else if controls_viewport(state, "terminal") {
        Some("terminal")
    } else {
        None
    }
}

pub(crate) fn host_session<'a>(
    state: &'a AppState,
    prefix: &str,
) -> Option<&'a TerminalSessionInfo> {
    if prefix == "center-terminal" {
        center_session_id(&state.shell).and_then(|root| {
            let id = state.terminal.active_pane_for_tab(root);
            state
                .terminal
                .sessions
                .iter()
                .find(|session| session.session_id == id)
        })
    } else {
        state.terminal.active_session()
    }
}

/// Resolve the terminal pane that owns a focused screen key. The legacy view
/// activates panes on pointer down, so paste follows the focused screen rather
/// than whichever host happens to be globally active.
pub(crate) fn paste_target_for_focus(state: &AppState, focused: &str) -> Option<String> {
    for prefix in ["center-terminal", "terminal"] {
        let center = prefix == "center-terminal";
        if focused == format!("{prefix}-screen") {
            return host_session(state, prefix).map(|session| session.session_id.clone());
        }
        let Some(rest) = focused.strip_prefix(&format!("{prefix}-pane-")) else {
            continue;
        };
        let Some(pane) = rest.strip_suffix("-screen") else {
            continue;
        };
        if state
            .terminal
            .sessions
            .iter()
            .any(|session| session.session_id == pane)
            && state.terminal.is_center_session(pane) == center
        {
            return Some(pane.to_string());
        }
    }
    None
}

/// Mirror the legacy hidden-textarea paste payload: plain text goes to the
/// PTY as-is; an empty text payload with an image or file sends Ctrl+V so the
/// shell/program can handle its own paste command.
pub(crate) fn clipboard_paste_payload(content: &rune::ClipboardContent) -> Option<(String, bool)> {
    let has_media = content.image().is_some() || !content.files().is_empty();
    let text = content.text().to_string();
    if text.is_empty() && !has_media {
        None
    } else {
        Some((text, has_media))
    }
}

pub(crate) fn host_snapshot<'a>(state: &'a AppState, prefix: &str) -> Option<&'a TerminalSnapshot> {
    host_session(state, prefix)
        .and_then(|session| state.terminal.snapshots.get(&session.session_id))
}

pub(crate) fn host_running(state: &AppState, prefix: &str) -> bool {
    host_session(state, prefix)
        .map(|session| {
            state
                .terminal
                .snapshots
                .get(&session.session_id)
                .map(|snapshot| snapshot.running)
                .unwrap_or(session.running)
        })
        .unwrap_or(false)
}

pub(crate) fn host_input<'a>(state: &'a AppState, prefix: &str) -> &'a rune::TextEdit {
    if prefix == "center-terminal" {
        &state.terminal.center_input
    } else {
        &state.terminal.input
    }
}

fn host_input_mut<'a>(state: &'a mut AppState, prefix: &str) -> &'a mut rune::TextEdit {
    if prefix == "center-terminal" {
        &mut state.terminal.center_input
    } else {
        &mut state.terminal.input
    }
}

pub(crate) fn host_search_matches(
    state: &AppState,
    prefix: &str,
) -> Vec<super::TerminalSearchMatch> {
    state
        .terminal
        .search_matches_with(host_snapshot(state, prefix))
}

fn search_target_key(state: &AppState, prefix: &str) -> Option<String> {
    if !state.terminal.search_open_for(prefix) {
        return None;
    }
    let matches = host_search_matches(state, prefix);
    let current = state.terminal.search_effective_current_for(&matches);
    let pane = host_session(state, prefix).map(|session| session.session_id.clone());
    let split =
        host_tab_id(state, prefix).is_some_and(|tab| state.terminal.pane_ids(&tab).len() > 1);
    matches.get(current).map(|matched| {
        if split {
            format!(
                "{prefix}-pane-{}-line-{}",
                pane.as_deref().unwrap_or_default(),
                matched.line
            )
        } else {
            format!("{prefix}-line-{}", matched.line)
        }
    })
}

#[cfg(test)]
pub(crate) fn grid_for_rect(rect: [f32; 4]) -> (u16, u16) {
    grid_for_rect_with_font(rect, TERMINAL_FONT_SIZE_DEFAULT)
}

/// The legacy default font size is 13; the Rune screen renders that default as
/// 11.5px with 6.9x16 cells. Other steps scale those cells proportionally so
/// the PTY grid reflows immediately with the same measured screen rect.
pub(crate) fn grid_for_rect_with_font(rect: [f32; 4], font_size: u16) -> (u16, u16) {
    let font_size = font_size.clamp(TERMINAL_FONT_SIZE_MIN, TERMINAL_FONT_SIZE_MAX) as f32;
    let scale = font_size / TERMINAL_FONT_SIZE_DEFAULT as f32;
    let usable_width = (rect[2] - TERMINAL_PADDING * 2.0).max(0.0);
    let usable_height = (rect[3] - TERMINAL_PADDING * 2.0).max(0.0);
    let cols =
        ((usable_width / (TERMINAL_CELL_WIDTH * scale)).floor() as i64).clamp(20, 300) as u16;
    let rows =
        ((usable_height / (TERMINAL_CELL_HEIGHT * scale)).floor() as i64).clamp(4, 120) as u16;
    (cols, rows)
}

fn screen_font_size(font_size: u16) -> f32 {
    11.5 * font_size.clamp(TERMINAL_FONT_SIZE_MIN, TERMINAL_FONT_SIZE_MAX) as f32
        / TERMINAL_FONT_SIZE_DEFAULT as f32
}

fn screen_line_height(font_size: u16) -> f32 {
    TERMINAL_CELL_HEIGHT * font_size.clamp(TERMINAL_FONT_SIZE_MIN, TERMINAL_FONT_SIZE_MAX) as f32
        / TERMINAL_FONT_SIZE_DEFAULT as f32
}

/// Legacy terminal canvas selection: `rgba(96, 165, 250, 0.22)` on dark
/// (`--editor-selection` in the dark theme) and `rgba(37, 99, 235, 0.18)` on
/// light. The text nodes paint this over the terminal background.
pub(crate) fn terminal_selection_color(tokens: AdloTokens) -> rune::Color {
    tokens.accent.alpha(if tokens.dark { 0.22 } else { 0.18 })
}

/// Ghostty's default 256-color palette (base16, xterm 6x6x6 cube and gray
/// ramp). The legacy terminal renders SGR indices through this palette
/// independent of the app light/dark theme.
pub(crate) fn terminal_ansi_color(color: TerminalColor, _tokens: AdloTokens) -> rune::Color {
    const BASE16: [u32; 16] = [
        0x1d1f21, 0xcc6666, 0xb5bd68, 0xf0c674, 0x81a2be, 0xb294bb, 0x8abeb7, 0xc5c8c6, 0x666666,
        0xd54e53, 0xb9ca4a, 0xe7c547, 0x7aa6da, 0xc397d8, 0x70c0b1, 0xeaeaea,
    ];
    let rgb = match color {
        TerminalColor::Rgb { r, g, b } => (r, g, b),
        TerminalColor::Indexed { index } => match index {
            0..=15 => {
                let value = BASE16[index as usize];
                (
                    ((value >> 16) & 0xff) as u8,
                    ((value >> 8) & 0xff) as u8,
                    (value & 0xff) as u8,
                )
            }
            16..=231 => {
                const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
                let value = (index - 16) as usize;
                (
                    LEVELS[value / 36],
                    LEVELS[(value / 6) % 6],
                    LEVELS[value % 6],
                )
            }
            232..=255 => {
                let value = 8 + 10 * (index - 232);
                (value, value, value)
            }
        },
    };
    rune::Color::srgb(((rgb.0 as u32) << 16) | ((rgb.1 as u32) << 8) | rgb.2 as u32)
}

/// Map protocol column runs onto Rune's byte-offset styled spans. The row stays
/// one text element, so selection, copy and search highlights keep working.
pub(crate) fn terminal_style_spans(
    line: &str,
    styled: Option<&TerminalStyledLine>,
    tokens: AdloTokens,
) -> Vec<rune::Span> {
    let Some(styled) = styled else {
        return Vec::new();
    };
    let mut byte_at: Vec<usize> = line.char_indices().map(|(byte, _)| byte).collect();
    let chars = byte_at.len();
    byte_at.push(line.len());
    let mut spans = Vec::new();
    for run in &styled.runs {
        let start = run.start as usize;
        let end = start.saturating_add(run.length as usize).min(chars);
        if start >= end {
            continue;
        }
        let foreground = run
            .foreground
            .map(|color| terminal_ansi_color(color, tokens));
        let background = run
            .background
            .map(|color| terminal_ansi_color(color, tokens));
        let (foreground, background) = if run.inverse {
            (
                background.or(Some(tokens.bg)),
                foreground.or(Some(tokens.text)),
            )
        } else {
            (foreground, background)
        };
        let foreground = if run.dim {
            foreground.unwrap_or(tokens.text).alpha(0.5)
        } else {
            foreground.unwrap_or(tokens.text)
        };
        let mut span = rune::Span::new(byte_at[start], byte_at[end])
            .mono()
            .color(foreground);
        if let Some(background) = background {
            span = span.bg(background, 0.0);
        }
        if run.bold {
            span = span.weight(700.0);
        }
        if run.italic {
            span = span.italic();
        }
        if run.underline {
            span = span.underline(foreground);
        }
        spans.push(span);
    }
    spans
}

fn terminal_cursor_cell(font_size: u16) -> (f32, f32) {
    let scale = font_size.clamp(TERMINAL_FONT_SIZE_MIN, TERMINAL_FONT_SIZE_MAX) as f32
        / TERMINAL_FONT_SIZE_DEFAULT as f32;
    (TERMINAL_CELL_WIDTH * scale, screen_line_height(font_size))
}

/// Draw the legacy canvas cursor. Unfocused screens use a hollow block; a
/// focused screen uses the DECSCUSR shape and blinks at 600ms when enabled.
fn terminal_cursor_overlay(
    key: String,
    snapshot: &TerminalSnapshot,
    focused: bool,
    blink_hidden: bool,
    tokens: AdloTokens,
    font_size: u16,
) -> Option<El> {
    if !snapshot.running || !snapshot.cursor_visible {
        return None;
    }
    let shape = if focused {
        if snapshot.cursor_blinking && blink_hidden {
            return None;
        }
        snapshot.cursor_style
    } else {
        TerminalCursorStyle::BlockHollow
    };
    let row = snapshot.cursor_row as usize;
    let col_index = snapshot.cursor_col as usize;
    if row >= snapshot.lines.len() || col_index >= snapshot.cols as usize {
        return None;
    }
    let (cell_w, cell_h) = terminal_cursor_cell(font_size);
    let x = TERMINAL_PADDING + col_index as f32 * cell_w;
    let y = TERMINAL_PADDING + row as f32 * cell_h;
    let glyph = snapshot
        .lines
        .get(row)
        .and_then(|line| line.chars().nth(col_index))
        .unwrap_or(' ');
    // Keep one stable absolute wrapper and drive its position through a live
    // offset (absolute insets are not re-applied to a reused node). Shape paint
    // lives in a shape-keyed child so DECSCUSR changes remount cleanly.
    let suffix = match shape {
        TerminalCursorStyle::Bar => "bar",
        TerminalCursorStyle::Underline => "underline",
        TerminalCursorStyle::BlockHollow => "block-hollow",
        TerminalCursorStyle::Block => "block",
    };
    let shape_key = format!("{key}-shape-{suffix}");
    let mut root = col()
        .key(key)
        .absolute(0.0, 0.0)
        .live_offset(&rune::Live::new([x, y]))
        .w(cell_w)
        .h(cell_h)
        .min_w(0.0)
        .min_h(0.0)
        .gap(0.0)
        .items_start();
    match shape {
        TerminalCursorStyle::Bar => {
            root = root.child(el().key(shape_key).w(1.0).h(cell_h).fill(tokens.text));
        }
        TerminalCursorStyle::Underline => {
            root = root.child(
                el().key(shape_key)
                    .w(cell_w)
                    .h(1.0)
                    .mt(cell_h - 1.0)
                    .fill(tokens.text),
            );
        }
        TerminalCursorStyle::BlockHollow => {
            root = root.child(el().key(shape_key).w(cell_w).h(cell_h).outline(
                1.0,
                -1.0,
                tokens.text,
            ));
        }
        TerminalCursorStyle::Block => {
            let mut shape_el = col()
                .key(shape_key)
                .w(cell_w)
                .h(cell_h)
                .gap(0.0)
                .fill(tokens.text);
            if glyph != ' ' {
                shape_el = shape_el.child(
                    rune::text(glyph.to_string())
                        .font(TextStyle::new(screen_font_size(font_size), 400.0).mono())
                        .color(tokens.terminal_bg)
                        .w(cell_w)
                        .h(cell_h)
                        .min_h(cell_h),
                );
            }
            root = root.child(shape_el);
        }
    }
    Some(root)
}

fn terminal_styled_row(snapshot: &TerminalSnapshot, index: usize) -> Option<&TerminalStyledLine> {
    let scrolled = snapshot.scrollback.len();
    if index < scrolled {
        snapshot.styled_scrollback.get(index)
    } else {
        snapshot.styled_lines.get(index - scrolled)
    }
}

fn terminal_button(
    tokens: AdloTokens,
    key: &str,
    label: &str,
    primary: bool,
    enabled: bool,
    handler: impl Fn(&mut AppState) + 'static,
) -> El {
    let fill = if primary {
        tokens.accent
    } else {
        tokens.surface
    };
    let hover = if primary {
        tokens.accent_hover
    } else {
        tokens.hover
    };
    let press = if primary {
        tokens.accent_hover
    } else {
        tokens.pressed
    };
    let border = if primary {
        tokens.accent
    } else {
        tokens.border
    };
    let color = if !enabled {
        tokens.text_muted
    } else if primary {
        tokens.on_accent
    } else {
        tokens.text
    };
    let button = row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .help(label.to_string())
        .focusable(enabled)
        .disabled(!enabled)
        .h(26.0)
        .min_h(26.0)
        .px(8.0)
        .items_center()
        .justify_center()
        .radius(3.0)
        .fill(fill)
        .border(1.0, border)
        .hover_fill(hover)
        .press_fill(press)
        .layer_opacity(if enabled { 1.0 } else { 0.45 })
        .child(txt(label.to_string(), color, 11.0, 500.0).truncate());
    if enabled {
        button.on_press(handler)
    } else {
        button
    }
}

struct IconButton<'a> {
    key: &'a str,
    glyph: &'static rune::Icon,
    label: &'a str,
    help: &'a str,
    enabled: bool,
    active: bool,
    size: f32,
}

fn icon_button(
    tokens: AdloTokens,
    spec: IconButton<'_>,
    handler: impl Fn(&mut AppState) + 'static,
) -> El {
    let IconButton {
        key,
        glyph,
        label,
        help,
        enabled,
        active,
        size,
    } = spec;
    let button = row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .help(help.to_string())
        .focusable(enabled)
        .disabled(!enabled)
        .size(size, size)
        .items_center()
        .justify_center()
        .radius(3.0)
        .fill(if active {
            tokens.pressed
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .layer_opacity(if enabled || active { 1.0 } else { 0.45 })
        .child(
            icon(glyph, if size < 26.0 { 12.0 } else { 14.0 }).color(if active {
                tokens.text
            } else {
                tokens.text_secondary
            }),
        );
    if enabled {
        button.on_press(handler)
    } else {
        button
    }
}

fn terminal_profile_icon(shell: &str) -> &'static rune::Icon {
    match shell.to_ascii_lowercase().as_str() {
        "powershell" | "powershell.exe" => &icons::PROFILE_POWERSHELL,
        "bash" => &icons::PROFILE_BASH,
        "cmd" | "cmd.exe" => &icons::PROFILE_CMD,
        _ => &icons::TERMINAL,
    }
}

#[allow(clippy::too_many_arguments)]
fn navigator_icon_button(
    tokens: AdloTokens,
    key: String,
    glyph: &'static rune::Icon,
    label: &str,
    size: f32,
    icon_size: f32,
    rest_color: rune::Color,
    active: bool,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .help(label.to_string())
        .focusable(true)
        .size(size, size)
        .items_center()
        .justify_center()
        .radius(2.0)
        .fill(if active {
            tokens.pressed
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .hover_group_pointer()
        .child(
            icon(glyph, icon_size)
                .color(rest_color)
                .group_color(tokens.text),
        )
}

fn split_title(state: &AppState, direction: &str) -> &'static str {
    let key = match direction {
        "up" => "terminal.splitUp",
        "down" => "terminal.splitDown",
        "left" => "terminal.splitLeft",
        _ => "terminal.splitRight",
    };
    t(state.language, key)
}

fn split_shortcut(direction: &str) -> &'static str {
    match direction {
        "up" => "Alt+Shift+↑",
        "down" => "Alt+Shift+↓",
        "left" => "Alt+Shift+←",
        _ => "Alt+Shift+→",
    }
}

fn split_dir_token(state: &AppState, direction: &str) -> &'static str {
    let key = match direction {
        "up" => "terminal.splitDirUp",
        "down" => "terminal.splitDirDown",
        "left" => "terminal.splitDirLeft",
        _ => "terminal.splitDirRight",
    };
    t(state.language, key)
}

fn split_arrow(direction: &str) -> &'static str {
    match direction {
        "up" => "↑",
        "down" => "↓",
        "left" => "←",
        _ => "→",
    }
}

pub(crate) fn split_direction_at(x: f32, y: f32, w: f32, h: f32) -> &'static str {
    let dx = x - w * 0.5;
    let dy = y - h * 0.5;
    if dx.abs() < 1.5 && dy.abs() < 1.5 {
        "right"
    } else if dx.abs() >= dy.abs() {
        if dx < 0.0 { "left" } else { "right" }
    } else if dy < 0.0 {
        "up"
    } else {
        "down"
    }
}

fn add_pane_key_direction(key: &rune::Key) -> Option<&'static str> {
    match key {
        rune::Key::Up => Some("up"),
        rune::Key::Down => Some("down"),
        rune::Key::Left => Some("left"),
        rune::Key::Right => Some("right"),
        _ => None,
    }
}

fn add_pane_button(state: &AppState, tokens: AdloTokens, prefix: &str, _center: bool) -> El {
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

fn add_pane_menu(state: &AppState, tokens: AdloTokens, prefix: &str, center: bool) -> El {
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
        let shortcut = split_shortcut(direction);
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

fn add_pane_tooltip(state: &AppState, tokens: AdloTokens, prefix: &str) -> Option<El> {
    let (host, direction, _) = state.terminal.add_pane_hover.as_ref()?;
    if host != prefix || state.terminal.add_pane_menu_open_for(prefix) {
        return None;
    }
    let title = split_title(state, direction);
    let shortcut = split_shortcut(direction);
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

fn terminal_add_pane_key(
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
        let shortcut = event.mods.alt
            && event.mods.shift
            && !event.mods.ctrl
            && !event.mods.cmd
            && !tx.text_focused();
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

fn terminal_add_pane_pointer_move(state: &mut AppState, event: &rune::PointerEvent, prefix: &str) {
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

fn text_toggle(
    tokens: AdloTokens,
    key: &str,
    label: &str,
    active: bool,
    enabled: bool,
    height: f32,
    handler: impl Fn(&mut AppState) + 'static,
) -> El {
    let mut toggle = row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .help(label.to_string())
        .focusable(enabled)
        .disabled(!enabled)
        .h(height)
        .min_h(height)
        .px(8.0)
        .items_center()
        .justify_center()
        .radius(999.0)
        .fill(if active {
            tokens.bg
        } else {
            rune::Color::TRANSPARENT
        })
        .layer_opacity(if enabled { 1.0 } else { 0.55 })
        .child(txt(label, tokens.text, 11.0, 500.0));
    if enabled {
        toggle = toggle.on_press(move |s: &mut AppState| handler(s));
    }
    toggle
}

fn normalized_path(path: &str) -> String {
    path.replace('\\', "/")
        .trim_end_matches('/')
        .to_ascii_lowercase()
}

fn selected_workspace_name(state: &AppState) -> Option<String> {
    state
        .terminal
        .preferred_workspace
        .as_deref()
        .and_then(|id| {
            state
                .files
                .workspaces
                .iter()
                .find(|workspace| workspace.id == id)
        })
        .or(state.files.current.as_ref())
        .map(|workspace| workspace.name.clone())
}

pub(crate) fn workspace_by_id<'a>(
    state: &'a AppState,
    id: &str,
) -> Option<&'a adlo_protocol::WorkspaceMeta> {
    state
        .files
        .workspaces
        .iter()
        .find(|workspace| workspace.id == id)
        .or_else(|| {
            state
                .files
                .current
                .as_ref()
                .filter(|workspace| workspace.id == id)
        })
}

pub(crate) fn workspace_id_by_name(state: &AppState, name: &str) -> Option<String> {
    state
        .files
        .workspaces
        .iter()
        .find(|workspace| workspace.name == name)
        .or_else(|| {
            state
                .files
                .current
                .as_ref()
                .filter(|workspace| workspace.name == name)
        })
        .map(|workspace| workspace.id.clone())
}

pub(crate) fn workspace_name_for_cwd(state: &AppState, cwd: &str) -> Option<String> {
    let target = normalized_path(cwd);
    if target.is_empty() {
        return None;
    }
    state
        .files
        .workspaces
        .iter()
        .find(|workspace| normalized_path(&workspace.root_path) == target)
        .or_else(|| {
            state
                .files
                .current
                .as_ref()
                .filter(|workspace| normalized_path(&workspace.root_path) == target)
        })
        .map(|workspace| workspace.name.clone())
}

fn input_row(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
    let language = state.language;
    let terminal = &state.terminal;
    let edit_prefix = prefix.to_string();
    let submit_prefix = prefix.to_string();
    let send_prefix = prefix.to_string();
    let input = text_input(
        host_input(state, prefix),
        TextStyle::new(12.0, 400.0).mono(),
    )
    .key(format!("{prefix}-input"))
    .label(t(language, "terminal.inputPlaceholder").to_string())
    .w_full()
    .grow(1.0)
    .min_w(0.0)
    .h(30.0)
    .min_h(30.0)
    .padding(6.0)
    .radius(2.0)
    .fill(tokens.surface)
    .border(1.0, tokens.border)
    .color(tokens.text)
    .placeholder(t(language, "terminal.inputCompact"), tokens.text_muted)
    .on_edit(move |s: &mut AppState| host_input_mut(s, &edit_prefix))
    .on_submit(move |s: &mut AppState, _tx: &mut rune::Tx| {
        dispatch(
            s,
            if submit_prefix == "center-terminal" {
                Action::TerminalCenterInputSubmit
            } else {
                Action::TerminalInputSubmit
            },
        );
    });
    let can_send = host_running(state, prefix) && !terminal.sending;
    row()
        .key(format!("{prefix}-input-row"))
        .w_full()
        .px(8.0)
        .py(5.0)
        .gap(6.0)
        .items_center()
        .border_sides([1.0, 0.0, 0.0, 0.0], tokens.border_subtle)
        .fill(tokens.bg)
        .child(input)
        .child(terminal_button(
            tokens,
            &format!("{prefix}-send"),
            t(
                language,
                if terminal.sending {
                    "terminal.sending"
                } else {
                    "terminal.send"
                },
            ),
            true,
            can_send,
            move |s: &mut AppState| {
                dispatch(
                    s,
                    if send_prefix == "center-terminal" {
                        Action::TerminalCenterInputSubmit
                    } else {
                        Action::TerminalInputSubmit
                    },
                );
            },
        ))
}

fn layout_toggle(state: &AppState, tokens: AdloTokens, prefix: &str, height: f32) -> El {
    let language = state.language;
    let tab_id = host_tab_id(state, prefix);
    let mode = tab_id
        .as_deref()
        .map(|tab| state.terminal.layout_mode(tab))
        .unwrap_or(PaneLayoutMode::Equal);
    let enabled = host_session(state, prefix).is_some();
    let equal_handler = {
        let tab_id = tab_id.clone();
        move |s: &mut AppState| {
            if let Some(tab_id) = tab_id.clone() {
                dispatch(
                    s,
                    Action::TerminalSetLayoutMode {
                        tab_id,
                        mode: PaneLayoutMode::Equal,
                    },
                );
            }
        }
    };
    let free_handler = {
        let tab_id = tab_id.clone();
        move |s: &mut AppState| {
            if let Some(tab_id) = tab_id.clone() {
                dispatch(
                    s,
                    Action::TerminalSetLayoutMode {
                        tab_id,
                        mode: PaneLayoutMode::Free,
                    },
                );
            }
        }
    };
    row()
        .key(format!("{prefix}-layout-toggle"))
        .role("group")
        .label(t(language, "terminal.layoutModeLabel").to_string())
        .h(height)
        .min_h(height)
        .px(1.0)
        .gap(1.0)
        .items_center()
        .radius(999.0)
        .fill(tokens.pressed)
        .child(text_toggle(
            tokens,
            &format!("{prefix}-layout-equal"),
            t(language, "terminal.layoutEqual"),
            mode == PaneLayoutMode::Equal,
            enabled,
            height - 2.0,
            equal_handler,
        ))
        .child(text_toggle(
            tokens,
            &format!("{prefix}-layout-free"),
            t(language, "terminal.layoutFree"),
            mode == PaneLayoutMode::Free,
            enabled,
            height - 2.0,
            free_handler,
        ))
}

fn shell_pill(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
    let language = state.language;
    let can_new = !state.terminal.creating && state.base_url.is_some();
    let shell_label = state.terminal.preferred_shell_label();
    let workspace_label = selected_workspace_name(state)
        .unwrap_or_else(|| t(language, "terminal.defaultDirectory").to_string());
    let mut main = row()
        .key(format!("{prefix}-new"))
        .role("button")
        .label(t(language, "terminal.new").to_string())
        .help(format!("{} · {}", t(language, "terminal.new"), shell_label))
        .focusable(can_new)
        .disabled(!can_new)
        .h(26.0)
        .min_h(26.0)
        .w(38.0)
        .min_w(38.0)
        .px(5.0)
        .gap(2.0)
        .items_center()
        .fill(rune::Color::TRANSPARENT)
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .layer_opacity(if can_new { 1.0 } else { 0.45 })
        .child(icon(&icons::PLUS, 12.0).color(tokens.text_secondary))
        .child(txt(shell_label, tokens.text_secondary, 11.0, 500.0).truncate());
    if can_new {
        main = main.on_press(|s: &mut AppState| dispatch(s, Action::TerminalNewSession));
    }
    let can_select = state.base_url.is_some();
    let mut toggle = row()
        .key(format!("{prefix}-shell-toggle"))
        .role("button")
        .label(format!(
            "{} · {}",
            t(language, "terminal.shellType"),
            workspace_label
        ))
        .help(format!(
            "{} · {}",
            t(language, "terminal.shellType"),
            workspace_label
        ))
        .focusable(can_select)
        .disabled(!can_select)
        .grow(1.0)
        .min_w(0.0)
        .h(26.0)
        .min_h(26.0)
        .px(5.0)
        .gap(2.0)
        .items_center()
        .fill(rune::Color::TRANSPARENT)
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .layer_opacity(if can_select { 1.0 } else { 0.45 })
        .child(txt(workspace_label, tokens.text_secondary, 11.0, 500.0).truncate())
        .child(icon(&icons::CHEVRON_DOWN, 12.0).color(tokens.text_secondary));
    if can_select {
        toggle =
            toggle.on_press(|s: &mut AppState| dispatch(s, Action::TerminalToggleSelectorMenu));
    }
    row()
        .key(format!("{prefix}-shell-pill"))
        .role("group")
        .label(t(language, "terminal.new").to_string())
        .w(89.0)
        .min_w(89.0)
        .h(26.0)
        .min_h(26.0)
        .gap(0.0)
        .items_center()
        .radius(4.0)
        .border(1.0, tokens.border)
        .fill(tokens.surface)
        .child(main)
        .child(toggle)
}

fn custom_layout_button(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
    let Some(tab_id) = host_tab_id(state, prefix) else {
        return el().key(format!("{prefix}-custom-layout-placeholder"));
    };
    if state.terminal.layout_mode(&tab_id) != PaneLayoutMode::Equal {
        return el().key(format!("{prefix}-custom-layout-placeholder"));
    }
    let label = t(state.language, "terminal.customLayout");
    let open = state.terminal.layout_card.is_open(prefix);
    let host = prefix.to_string();
    icon_button(
        tokens,
        IconButton {
            key: &format!("{prefix}-custom-layout"),
            glyph: &icons::CUSTOM_LAYOUT,
            label,
            help: label,
            enabled: true,
            active: open,
            size: 28.0,
        },
        move |s: &mut AppState| {
            dispatch(
                s,
                Action::TerminalToggleLayoutCard {
                    prefix: host.clone(),
                },
            );
        },
    )
}

fn pane_base_color(index: usize) -> rune::Color {
    const PALETTE: [u32; 8] = [
        0xe5484d, 0xf76b15, 0xf5b700, 0x30a46c, 0x12a594, 0x0091ff, 0x6e56cf, 0xd6409f,
    ];
    if let Some(packed) = PALETTE.get(index) {
        return rune::Color::srgb(*packed);
    }
    // Legacy panes beyond the eight identity colors use the golden angle in HSL.
    let hue = ((index as f32 * 137.508).round() as i32).rem_euclid(360) as f32;
    let chroma = (1.0 - (2.0_f32 * 0.45 - 1.0).abs()) * 0.60;
    let sector = hue / 60.0;
    let x = chroma * (1.0 - (sector % 2.0 - 1.0).abs());
    let (r, g, b) = match sector as u32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    let m = 0.45 - chroma / 2.0;
    let channel = |v: f32| ((v + m).clamp(0.0, 1.0) * 255.0).round() as u8;
    rune::Color::srgb_u8(channel(r), channel(g), channel(b))
}

fn pane_tile_color(index: usize, dark: bool) -> rune::Color {
    let base = pane_base_color(index).to_oklab();
    let tint = if dark {
        rune::Color::BLACK.to_oklab()
    } else {
        rune::Color::WHITE.to_oklab()
    };
    let weight = if dark { 0.68 } else { 0.52 };
    rune::Color::from_oklab_mapped([
        base[0] * weight + tint[0] * (1.0 - weight),
        base[1] * weight + tint[1] * (1.0 - weight),
        base[2] * weight + tint[2] * (1.0 - weight),
        1.0,
    ])
}

fn layout_card_drag_handler(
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

fn layout_card_swap_action(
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

fn layout_card(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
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

fn layout_card_scrim(prefix: &str) -> El {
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

fn right_toolbar(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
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

fn center_toolbar(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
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

fn navigator(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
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
            terminal.navigator_active_workspace.as_deref()
                == Some(super::TERMINAL_INDEPENDENT_GROUP_ID)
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

#[allow(clippy::too_many_arguments)]
fn group_menu_row(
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

fn group_menu(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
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

#[allow(clippy::too_many_arguments)]
fn more_menu_item(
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

fn more_menu(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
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
fn tab_menu_item(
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

fn tab_menu(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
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

fn selector_menu(state: &AppState, tokens: AdloTokens, prefix: &str, x: f32, y: f32) -> El {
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

fn region_actions(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
    let language = state.language;
    let maximize_label = t(language, "terminal.maximize");
    let maximize_pending = t(language, "terminal.maximizePending");
    let kill_label = t(language, "terminal.kill");
    let kill_prefix = prefix.to_string();
    row()
        .key(format!("{prefix}-region-actions"))
        .absolute(0.0, 8.0)
        .w_full()
        .px(8.0)
        .gap(4.0)
        .items_center()
        .justify_end()
        .child(icon_button(
            tokens,
            IconButton {
                key: &format!("{prefix}-maximize"),
                glyph: &icons::PANELS_EXPAND,
                label: maximize_label,
                help: maximize_pending,
                enabled: false,
                active: false,
                size: 22.0,
            },
            |_s: &mut AppState| {},
        ))
        .child(icon_button(
            tokens,
            IconButton {
                key: &format!("{prefix}-kill"),
                glyph: &icons::CLOSE,
                label: kill_label,
                help: kill_label,
                enabled: host_running(state, prefix) && host_session(state, prefix).is_some(),
                active: false,
                size: 22.0,
            },
            move |s: &mut AppState| dispatch(s, Action::TerminalKillAt(kill_prefix.clone())),
        ))
}

fn search_bar(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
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

fn host_tab_id(state: &AppState, prefix: &str) -> Option<String> {
    if prefix == "center-terminal" {
        center_session_id(&state.shell).map(|root| state.terminal.tab_id_for_session(root))
    } else {
        host_session(state, prefix)
            .map(|session| state.terminal.tab_id_for_session(&session.session_id))
    }
}

fn split_layout_el(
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

fn split_pane_view(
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
        .fill(tokens.terminal_bg)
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
        let screen_focus = screen_key.clone();
        let cursor_screen_key = screen_key.clone();
        let cursor_focus_key = screen_key.clone();
        let focus_pane = session_id.to_string();
        let press_pane = session_id.to_string();
        let press_focus = screen_key.clone();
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
                    dispatch(
                        s,
                        Action::TerminalFocusPane {
                            session_id: press_pane.clone(),
                            center,
                        },
                    );
                }
            })
            .on_press(move |s: &mut AppState, tx: &mut rune::Tx| {
                tx.focus(screen_focus.clone(), true);
                dispatch(
                    s,
                    Action::TerminalFocusPane {
                        session_id: focus_pane.clone(),
                        center,
                    },
                );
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
                .key(format!("{prefix}-pane-{session_id}-line-{index}"))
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
                let links = super::terminal_url_links(line);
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
            }
            lines = lines.child(line_el);
        }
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
        let cursor = terminal_cursor_overlay(
            format!("{prefix}-pane-{session_id}-cursor"),
            snapshot,
            focused,
            state.terminal.cursor_blink_hidden,
            tokens,
            font_size,
        );
        let mut wrap = col()
            .key(format!("{prefix}-pane-{session_id}-screen-wrap"))
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(0.0)
            .child(lines);
        if let Some(cursor) = cursor {
            wrap = wrap.child(cursor);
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

fn split_dividers_overlay(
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

fn free_drag_handler(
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

fn free_pane_handles(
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

fn split_body(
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

fn body(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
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
                let links = super::terminal_url_links(line);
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

fn center_chooser(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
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
