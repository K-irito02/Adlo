//! Terminal host lookup, grid geometry, cursor overlay, ANSI/selection colors and split hints.

use adlo_protocol::{
    TerminalColor, TerminalCursorStyle, TerminalSessionInfo, TerminalSnapshot, TerminalStyledLine,
    TerminalUnderlineStyle,
};
use rune::{El, TextStyle, col, el};

use crate::app::state::{AppState, CenterTabKind, Screen, ToolId};
use crate::design::theme::AdloTokens;
use crate::i18n::t;

use super::super::{
    TERMINAL_FONT_SIZE_DEFAULT, TERMINAL_FONT_SIZE_MAX, TERMINAL_FONT_SIZE_MIN, TerminalImePreedit,
    TerminalScrollMetrics, TerminalSearchMatch, center_session_id,
};
use super::{TERMINAL_CELL_HEIGHT, TERMINAL_CELL_WIDTH, TERMINAL_PADDING};

pub(super) fn controls_viewport(state: &AppState, prefix: &str) -> bool {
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

pub(super) fn host_input_mut<'a>(state: &'a mut AppState, prefix: &str) -> &'a mut rune::TextEdit {
    if prefix == "center-terminal" {
        &mut state.terminal.center_input
    } else {
        &mut state.terminal.input
    }
}

pub(crate) fn host_search_matches(state: &AppState, prefix: &str) -> Vec<TerminalSearchMatch> {
    state
        .terminal
        .search_matches_with(host_snapshot(state, prefix))
}

pub(super) fn search_target_key(state: &AppState, prefix: &str) -> Option<String> {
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

pub(super) fn screen_font_size(font_size: u16) -> f32 {
    11.5 * font_size.clamp(TERMINAL_FONT_SIZE_MIN, TERMINAL_FONT_SIZE_MAX) as f32
        / TERMINAL_FONT_SIZE_DEFAULT as f32
}

pub(super) fn screen_line_height(font_size: u16) -> f32 {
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

/// Resolve a protocol colour, applying OSC 4 palette overrides when supplied.
pub(crate) fn terminal_snapshot_color(
    color: TerminalColor,
    snapshot: &TerminalSnapshot,
    tokens: AdloTokens,
) -> rune::Color {
    if let TerminalColor::Indexed { index } = color
        && let Some(overridden) = snapshot.palette.get(&index)
    {
        return match overridden {
            TerminalColor::Rgb { r, g, b } => {
                rune::Color::srgb(((u32::from(*r)) << 16) | ((u32::from(*g)) << 8) | u32::from(*b))
            }
            TerminalColor::Indexed { index } => {
                terminal_ansi_color(TerminalColor::Indexed { index: *index }, tokens)
            }
        };
    }
    terminal_ansi_color(color, tokens)
}

/// Default terminal foreground, honoring OSC 10 overrides.
pub(crate) fn terminal_screen_fg(snapshot: &TerminalSnapshot, tokens: AdloTokens) -> rune::Color {
    snapshot
        .foreground_color
        .map(|color| terminal_snapshot_color(color, snapshot, tokens))
        .unwrap_or(tokens.text)
}

/// Default terminal canvas background, honoring OSC 11 overrides.
pub(crate) fn terminal_screen_bg(snapshot: &TerminalSnapshot, tokens: AdloTokens) -> rune::Color {
    snapshot
        .background_color
        .map(|color| terminal_snapshot_color(color, snapshot, tokens))
        .unwrap_or(tokens.terminal_bg)
}

/// Row text padded with spaces up to the end of any trailing background run so
/// full-width SGR backgrounds paint past the authored glyphs. Selection copy
/// trims trailing whitespace, preserving the legacy copy output.
pub(crate) fn terminal_line_text(line: &str, styled: Option<&TerminalStyledLine>) -> String {
    let chars = line.chars().count();
    let mut needed = chars;
    if let Some(styled) = styled {
        for run in &styled.runs {
            if run.background.is_some() {
                let end = (run.start as usize).saturating_add(run.length as usize);
                needed = needed.max(end);
            }
        }
        if styled.width > 0 {
            needed = needed.max(chars);
        }
    }
    let needed = needed.min(chars.max(512));
    if needed > chars {
        let mut out = String::with_capacity(line.len() + needed - chars);
        out.push_str(line);
        out.extend(std::iter::repeat_n(' ', needed - chars));
        out
    } else if line.is_empty() {
        " ".to_string()
    } else {
        line.to_string()
    }
}

/// Strikethrough and overline decorations derived from extended SGR runs.
#[derive(Clone, Debug, Default)]
pub(crate) struct TerminalLineDecorations {
    pub strikes: Vec<(usize, usize, Option<rune::Color>)>,
    pub overlines: Vec<(usize, usize, Option<rune::Color>)>,
}

fn byte_offsets(line: &str) -> (Vec<usize>, usize) {
    let mut byte_at: Vec<usize> = line.char_indices().map(|(byte, _)| byte).collect();
    let chars = byte_at.len();
    byte_at.push(line.len());
    (byte_at, chars)
}

fn run_foreground(
    run: &adlo_protocol::TerminalStyleRun,
    snapshot: Option<&TerminalSnapshot>,
    tokens: AdloTokens,
    default_fg: rune::Color,
) -> Option<rune::Color> {
    run.foreground
        .map(|color| match snapshot {
            Some(snapshot) => terminal_snapshot_color(color, snapshot, tokens),
            None => terminal_ansi_color(color, tokens),
        })
        .or(Some(default_fg))
        .filter(|_| !run.inverse)
}

/// Map protocol column runs onto Rune's byte-offset styled spans. The row stays
/// one text element, so selection, copy and search highlights keep working.
#[allow(dead_code)]
pub(crate) fn terminal_style_spans(
    line: &str,
    styled: Option<&TerminalStyledLine>,
    tokens: AdloTokens,
) -> Vec<rune::Span> {
    terminal_style_spans_for(line, styled, tokens, None)
}

pub(crate) fn terminal_style_spans_for(
    line: &str,
    styled: Option<&TerminalStyledLine>,
    tokens: AdloTokens,
    snapshot: Option<&TerminalSnapshot>,
) -> Vec<rune::Span> {
    let Some(styled) = styled else {
        return Vec::new();
    };
    let (byte_at, chars) = byte_offsets(line);
    let default_fg = snapshot
        .map(|snapshot| terminal_screen_fg(snapshot, tokens))
        .unwrap_or(tokens.text);
    let default_bg = snapshot
        .map(|snapshot| terminal_screen_bg(snapshot, tokens))
        .unwrap_or(tokens.terminal_bg);
    let resolve = |color: TerminalColor| match snapshot {
        Some(snapshot) => terminal_snapshot_color(color, snapshot, tokens),
        None => terminal_ansi_color(color, tokens),
    };
    let mut spans = Vec::new();
    for run in &styled.runs {
        let start = run.start as usize;
        let end = start.saturating_add(run.length as usize).min(chars);
        if start >= end {
            continue;
        }
        let foreground = run.foreground.map(resolve);
        let background = run.background.map(resolve);
        let (mut foreground, background) = if run.inverse {
            (
                background.unwrap_or(default_bg),
                Some(foreground.unwrap_or(default_fg)),
            )
        } else {
            (foreground.unwrap_or(default_fg), background)
        };
        if run.invisible {
            foreground = foreground.alpha(0.0);
        } else if run.faint || run.dim {
            foreground = foreground.alpha(0.55);
        }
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
        let has_underline = run.underline || run.underline_style != TerminalUnderlineStyle::None;
        if has_underline {
            let underline_color = run.underline_color.map(resolve).unwrap_or(foreground);
            span = span.underline(underline_color);
        }
        spans.push(span);
    }
    spans
}

pub(crate) fn terminal_line_decorations(
    line: &str,
    styled: Option<&TerminalStyledLine>,
    tokens: AdloTokens,
    snapshot: Option<&TerminalSnapshot>,
) -> TerminalLineDecorations {
    let Some(styled) = styled else {
        return TerminalLineDecorations::default();
    };
    let (byte_at, chars) = byte_offsets(line);
    let default_fg = snapshot
        .map(|snapshot| terminal_screen_fg(snapshot, tokens))
        .unwrap_or(tokens.text);
    let mut decorations = TerminalLineDecorations::default();
    for run in &styled.runs {
        let start = run.start as usize;
        let end = start.saturating_add(run.length as usize).min(chars);
        if start >= end {
            continue;
        }
        let range = (byte_at[start], byte_at[end]);
        let color = run_foreground(run, snapshot, tokens, default_fg);
        if run.strikethrough {
            decorations.strikes.push((range.0, range.1, color));
        }
        if run.overline {
            decorations.overlines.push((range.0, range.1, color));
        }
    }
    decorations
}

pub(super) fn terminal_cursor_cell(font_size: u16) -> (f32, f32) {
    let scale = font_size.clamp(TERMINAL_FONT_SIZE_MIN, TERMINAL_FONT_SIZE_MAX) as f32
        / TERMINAL_FONT_SIZE_DEFAULT as f32;
    (TERMINAL_CELL_WIDTH * scale, screen_line_height(font_size))
}

/// Draw the legacy canvas cursor. Unfocused screens use a hollow block; a
/// focused screen uses the DECSCUSR shape and blinks at 600ms when enabled.
/// Content-space position of a visible grid cell, accounting for scrollback
/// rows and the current scroll offset. Returns `None` when the cell is outside
/// the scrolled viewport.
pub(super) fn terminal_grid_cell_position(
    snapshot: &TerminalSnapshot,
    row: usize,
    col: usize,
    font_size: u16,
    scroll: Option<TerminalScrollMetrics>,
) -> Option<(f32, f32)> {
    let (cell_w, cell_h) = terminal_cursor_cell(font_size);
    let content_row = snapshot.scrollback.len() + row;
    let offset = scroll.map(|metrics| metrics.offset).unwrap_or(0.0);
    let x = TERMINAL_PADDING + col as f32 * cell_w;
    let y = TERMINAL_PADDING + content_row as f32 * cell_h - offset;
    if let Some(metrics) = scroll
        && metrics.viewport > 0.0
        && (y + cell_h <= 0.0 || y >= metrics.viewport)
    {
        return None;
    }
    Some((x, y))
}

pub(super) fn terminal_cursor_overlay(
    key: String,
    snapshot: &TerminalSnapshot,
    focused: bool,
    blink_hidden: bool,
    tokens: AdloTokens,
    font_size: u16,
    scroll: Option<TerminalScrollMetrics>,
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
    let (x, y) = terminal_grid_cell_position(snapshot, row, col_index, font_size, scroll)?;
    let cursor_color = snapshot
        .cursor_color
        .map(|color| terminal_snapshot_color(color, snapshot, tokens))
        .unwrap_or(tokens.text);
    let screen_bg = terminal_screen_bg(snapshot, tokens);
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
            root = root.child(el().key(shape_key).w(1.0).h(cell_h).fill(cursor_color));
        }
        TerminalCursorStyle::Underline => {
            root = root.child(
                el().key(shape_key)
                    .w(cell_w)
                    .h(1.0)
                    .mt(cell_h - 1.0)
                    .fill(cursor_color),
            );
        }
        TerminalCursorStyle::BlockHollow => {
            root = root.child(el().key(shape_key).w(cell_w).h(cell_h).outline(
                1.0,
                -1.0,
                cursor_color,
            ));
        }
        TerminalCursorStyle::Block => {
            let mut shape_el = col()
                .key(shape_key)
                .w(cell_w)
                .h(cell_h)
                .gap(0.0)
                .fill(cursor_color);
            if glyph != ' ' {
                shape_el = shape_el.child(
                    rune::text(glyph.to_string())
                        .font(TextStyle::new(screen_font_size(font_size), 400.0).mono())
                        .color(screen_bg)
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

/// Draw the in-progress IME composition at the terminal cursor cell, offset
/// with scrollback like the cursor overlay. The cursor is hidden by the
/// caller while a composition is active.
pub(crate) fn terminal_preedit_overlay(
    key: String,
    snapshot: &TerminalSnapshot,
    preedit: &TerminalImePreedit,
    tokens: AdloTokens,
    font_size: u16,
    scroll: Option<TerminalScrollMetrics>,
) -> Option<El> {
    if !snapshot.running || preedit.text.is_empty() {
        return None;
    }
    let row = snapshot.cursor_row as usize;
    let col_index = snapshot.cursor_col as usize;
    if row >= snapshot.lines.len() || col_index >= snapshot.cols as usize {
        return None;
    }
    let (cell_w, cell_h) = terminal_cursor_cell(font_size);
    let (x, y) = terminal_grid_cell_position(snapshot, row, col_index, font_size, scroll)?;
    let foreground = terminal_screen_fg(snapshot, tokens);
    let background = terminal_screen_bg(snapshot, tokens);
    let underline = tokens.accent;
    let text_width = (preedit.text.chars().count() as f32 * cell_w).max(cell_w);
    let text_el = rune::text(preedit.text.clone())
        .key(format!("{key}-text"))
        .font(TextStyle::new(screen_font_size(font_size), 400.0).mono())
        .color(foreground)
        .w(text_width)
        .min_h(cell_h);
    Some(
        col()
            .key(key)
            .absolute(0.0, 0.0)
            .live_offset(&rune::Live::new([x, y]))
            .h(cell_h)
            .min_h(0.0)
            .gap(0.0)
            .fill(background)
            .child(text_el)
            .child(el().w(text_width).h(1.0).fill(underline)),
    )
}

pub(super) fn terminal_styled_row(
    snapshot: &TerminalSnapshot,
    index: usize,
) -> Option<&TerminalStyledLine> {
    let scrolled = snapshot.scrollback.len();
    if index < scrolled {
        snapshot.styled_scrollback.get(index)
    } else {
        snapshot.styled_lines.get(index - scrolled)
    }
}

pub(super) fn split_title(state: &AppState, direction: &str) -> &'static str {
    let key = match direction {
        "up" => "terminal.splitUp",
        "down" => "terminal.splitDown",
        "left" => "terminal.splitLeft",
        _ => "terminal.splitRight",
    };
    t(state.language, key)
}

pub(super) fn split_shortcut(state: &AppState, direction: &str) -> String {
    let id = format!("terminal.split-{direction}");
    let Some(raw) =
        crate::features::settings::shortcuts::effective_keybind(&state.preferences, &id)
    else {
        return String::new();
    };
    crate::features::settings::shortcuts::format_keybind(&raw)
}

pub(super) fn split_dir_token(state: &AppState, direction: &str) -> &'static str {
    let key = match direction {
        "up" => "terminal.splitDirUp",
        "down" => "terminal.splitDirDown",
        "left" => "terminal.splitDirLeft",
        _ => "terminal.splitDirRight",
    };
    t(state.language, key)
}

pub(super) fn split_arrow(direction: &str) -> &'static str {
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

pub(super) fn host_tab_id(state: &AppState, prefix: &str) -> Option<String> {
    if prefix == "center-terminal" {
        center_session_id(&state.shell).map(|root| state.terminal.tab_id_for_session(root))
    } else {
        host_session(state, prefix)
            .map(|session| state.terminal.tab_id_for_session(&session.session_id))
    }
}
