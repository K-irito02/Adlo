//! Real PTY session adapter with a compact VT screen model.
//!
//! `rust-pty` provides the native ConPTY/Unix PTY; this module owns session
//! lifecycle, a bounded screen buffer with bounded scrollback for Rune
//! snapshots, and a small ANSI command subset sufficient for interactive
//! shells. Full VT compatibility, colors and cursor styling remain later
//! terminal slices.

use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use adlo_protocol::{
    TerminalColor, TerminalCreateRequest, TerminalCursorStyle, TerminalSessionInfo,
    TerminalSnapshot, TerminalStyleRun, TerminalStyledLine,
};
use rust_pty::{NativePtySystem, PtyConfig, PtyMaster, PtySystem, WindowSize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc;

static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);

/// Matches the legacy terminal emulator's scrollback capacity.
pub const SCROLLBACK_LINES: usize = 5000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ParserState {
    Ground,
    Escape,
    EscapeIntermediate,
    Csi,
    Osc,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct CellStyle {
    foreground: Option<TerminalColor>,
    background: Option<TerminalColor>,
    bold: bool,
    dim: bool,
    italic: bool,
    underline: bool,
    inverse: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Cell {
    ch: char,
    style: CellStyle,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            ch: ' ',
            style: CellStyle::default(),
        }
    }
}

#[derive(Debug)]
struct SavedMainScreen {
    cells: Vec<Vec<Cell>>,
    row: usize,
    col: usize,
    saved: (usize, usize),
    saved_style: CellStyle,
}

/// Compact screen grid: cursor movement, line wrapping, scroll, erase, basic
/// SGR colors and text attributes, alternate screen, scroll regions, cursor
/// visibility/style, plus a bounded scrollback of rows that leave the top of
/// the primary screen.
#[derive(Debug)]
pub struct TerminalScreen {
    cols: usize,
    rows: usize,
    cells: Vec<Vec<Cell>>,
    history: VecDeque<Vec<Cell>>,
    row: usize,
    col: usize,
    saved: (usize, usize),
    saved_style: CellStyle,
    style: CellStyle,
    state: ParserState,
    csi: String,
    osc_escaped: bool,
    cursor_visible: bool,
    cursor_style: TerminalCursorStyle,
    cursor_blinking: bool,
    scroll_top: usize,
    scroll_bottom: usize,
    alternate: Option<SavedMainScreen>,
    last_char: Option<char>,
}

impl TerminalScreen {
    pub fn new(rows: usize, cols: usize) -> Self {
        let rows = rows.max(1);
        let cols = cols.max(1);
        Self {
            cols,
            rows,
            cells: vec![vec![Cell::default(); cols]; rows],
            history: VecDeque::new(),
            row: 0,
            col: 0,
            saved: (0, 0),
            saved_style: CellStyle::default(),
            style: CellStyle::default(),
            state: ParserState::Ground,
            csi: String::new(),
            osc_escaped: false,
            cursor_visible: true,
            cursor_style: TerminalCursorStyle::Block,
            cursor_blinking: true,
            scroll_top: 0,
            scroll_bottom: rows - 1,
            alternate: None,
            last_char: None,
        }
    }

    fn blank_row(&self) -> Vec<Cell> {
        vec![Cell::default(); self.cols]
    }

    fn clear(&mut self) {
        self.cells = vec![self.blank_row(); self.rows];
        self.row = 0;
        self.col = 0;
    }

    pub fn resize(&mut self, rows: usize, cols: usize) {
        let rows = rows.max(1);
        let cols = cols.max(1);
        let mut next = vec![vec![Cell::default(); cols]; rows];
        for (r, row) in next.iter_mut().enumerate().take(self.rows) {
            for (c, cell) in row.iter_mut().enumerate().take(self.cols) {
                *cell = self.cells[r][c];
            }
        }
        self.cells = next;
        self.rows = rows;
        self.cols = cols;
        self.row = self.row.min(rows - 1);
        self.col = self.col.min(cols - 1);
        self.scroll_top = self.scroll_top.min(rows - 1);
        self.scroll_bottom = rows - 1;
    }

    fn scroll_up_region(&mut self, top: usize, bottom: usize, count: usize) {
        if self.rows < 2 || top > bottom || bottom >= self.rows {
            return;
        }
        let full_primary = top == 0 && bottom == self.rows - 1 && self.alternate.is_none();
        for _ in 0..count.max(1) {
            if full_primary {
                if self.history.len() == SCROLLBACK_LINES {
                    self.history.pop_front();
                }
                self.history.push_back(self.cells[0].clone());
            }
            self.cells.remove(top);
            self.cells.insert(bottom, self.blank_row());
        }
    }

    fn scroll_down_region(&mut self, top: usize, bottom: usize, count: usize) {
        if self.rows < 2 || top > bottom || bottom >= self.rows {
            return;
        }
        for _ in 0..count.max(1) {
            self.cells.remove(bottom);
            self.cells.insert(top, self.blank_row());
        }
    }

    fn scroll_up(&mut self) {
        let top = self.scroll_top;
        let bottom = self.scroll_bottom;
        self.scroll_up_region(top, bottom, 1);
    }

    fn next_line(&mut self) {
        if self.row == self.scroll_bottom {
            self.scroll_up();
        } else if self.row + 1 < self.rows {
            self.row += 1;
        }
    }

    fn reverse_index(&mut self) {
        if self.row == self.scroll_top {
            let top = self.scroll_top;
            let bottom = self.scroll_bottom;
            self.scroll_down_region(top, bottom, 1);
        } else {
            self.row = self.row.saturating_sub(1);
        }
    }

    fn put_char(&mut self, ch: char) {
        if self.col >= self.cols {
            self.col = 0;
            self.next_line();
        }
        self.cells[self.row][self.col] = Cell {
            ch,
            style: self.style,
        };
        self.last_char = Some(ch);
        self.col += 1;
        if self.col >= self.cols {
            self.col = 0;
            self.next_line();
        }
    }

    fn save_cursor(&mut self) {
        self.saved = (self.row, self.col);
        self.saved_style = self.style;
    }

    fn restore_cursor(&mut self) {
        self.row = self.saved.0.min(self.rows - 1);
        self.col = self.saved.1.min(self.cols - 1);
        self.style = self.saved_style;
    }

    fn enter_alternate_screen(&mut self, clear: bool) {
        if self.alternate.is_some() {
            if clear {
                self.cells = vec![self.blank_row(); self.rows];
                self.row = 0;
                self.col = 0;
            }
            return;
        }
        let blank = vec![self.blank_row(); self.rows];
        let main = SavedMainScreen {
            cells: std::mem::replace(&mut self.cells, blank),
            row: self.row,
            col: self.col,
            saved: self.saved,
            saved_style: self.saved_style,
        };
        self.alternate = Some(main);
        self.row = 0;
        self.col = 0;
        self.scroll_top = 0;
        self.scroll_bottom = self.rows - 1;
    }

    fn leave_alternate_screen(&mut self) {
        let Some(main) = self.alternate.take() else {
            return;
        };
        self.cells = main.cells;
        self.row = main.row.min(self.rows - 1);
        self.col = main.col.min(self.cols - 1);
        self.saved = main.saved;
        self.saved_style = main.saved_style;
        self.scroll_top = 0;
        self.scroll_bottom = self.rows - 1;
    }

    fn reset_terminal(&mut self) {
        self.cells = vec![self.blank_row(); self.rows];
        self.history.clear();
        self.alternate = None;
        self.row = 0;
        self.col = 0;
        self.saved = (0, 0);
        self.saved_style = CellStyle::default();
        self.style = CellStyle::default();
        self.cursor_visible = true;
        self.cursor_style = TerminalCursorStyle::Block;
        self.cursor_blinking = true;
        self.scroll_top = 0;
        self.scroll_bottom = self.rows - 1;
        self.last_char = None;
    }

    fn handle_private_mode(&mut self, set: bool, codes: &[i32]) {
        for &code in codes {
            match code {
                12 => self.cursor_blinking = set,
                25 => self.cursor_visible = set,
                47 | 1047 | 1049 => {
                    if set {
                        self.enter_alternate_screen(code == 1049);
                    } else {
                        self.leave_alternate_screen();
                    }
                }
                1048 => {
                    if set {
                        self.save_cursor();
                    } else {
                        self.restore_cursor();
                    }
                }
                _ => {}
            }
        }
    }

    fn param(&self, parts: &[i32], index: usize, default: i32) -> i32 {
        parts
            .get(index)
            .copied()
            .filter(|value| *value > 0)
            .unwrap_or(default)
    }

    fn erase_display(&mut self, mode: i32) {
        match mode {
            0 => {
                for col in self.col..self.cols {
                    self.cells[self.row][col] = Cell::default();
                }
                for row in (self.row + 1)..self.rows {
                    self.cells[row] = self.blank_row();
                }
            }
            1 => {
                for row in 0..self.row {
                    self.cells[row] = self.blank_row();
                }
                for col in 0..=self.col.min(self.cols - 1) {
                    self.cells[self.row][col] = Cell::default();
                }
            }
            _ => self.clear(),
        }
    }

    fn erase_line(&mut self, mode: i32) {
        match mode {
            0 => {
                for col in self.col..self.cols {
                    self.cells[self.row][col] = Cell::default();
                }
            }
            1 => {
                for col in 0..=self.col.min(self.cols - 1) {
                    self.cells[self.row][col] = Cell::default();
                }
            }
            _ => self.cells[self.row] = self.blank_row(),
        }
    }

    fn handle_csi(&mut self, final_char: char) {
        let raw = std::mem::take(&mut self.csi);
        let private_mode = raw.starts_with('?');
        let numeric: Vec<i32> = raw
            .trim_start_matches(['?', '>', '!'])
            .split(';')
            .map(|part| {
                part.split(':')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .parse::<i32>()
                    .unwrap_or(0)
            })
            .collect();
        match final_char {
            'A' => self.row = self.row.saturating_sub(self.param(&numeric, 0, 1) as usize),
            'B' => {
                self.row = (self.row + self.param(&numeric, 0, 1) as usize).min(self.rows - 1);
            }
            'C' => {
                self.col = (self.col + self.param(&numeric, 0, 1) as usize).min(self.cols - 1);
            }
            'D' => self.col = self.col.saturating_sub(self.param(&numeric, 0, 1) as usize),
            'E' => {
                self.row = (self.row + self.param(&numeric, 0, 1) as usize).min(self.rows - 1);
                self.col = 0;
            }
            'F' => {
                self.row = self.row.saturating_sub(self.param(&numeric, 0, 1) as usize);
                self.col = 0;
            }
            'G' => {
                self.col = (self.param(&numeric, 0, 1) as usize - 1).min(self.cols - 1);
            }
            'H' | 'f' => {
                self.row = (self.param(&numeric, 0, 1) as usize - 1).min(self.rows - 1);
                self.col = (self.param(&numeric, 1, 1) as usize - 1).min(self.cols - 1);
            }
            'I' => {
                let count = self.param(&numeric, 0, 1) as usize;
                for _ in 0..count {
                    let next = ((self.col / 8) + 1) * 8;
                    self.col = next.min(self.cols - 1);
                }
            }
            'J' => self.erase_display(numeric.first().copied().unwrap_or(0)),
            'K' => self.erase_line(numeric.first().copied().unwrap_or(0)),
            'L' => {
                let count = self.param(&numeric, 0, 1) as usize;
                let bottom = self.scroll_bottom.min(self.rows - 1);
                if self.row <= bottom {
                    for _ in 0..count {
                        self.cells.remove(bottom);
                        self.cells.insert(self.row, self.blank_row());
                    }
                }
            }
            'M' => {
                let count = self.param(&numeric, 0, 1) as usize;
                let top = self.scroll_top.min(self.rows - 1);
                let bottom = self.scroll_bottom.min(self.rows - 1);
                if self.row >= top && self.row <= bottom {
                    for _ in 0..count {
                        self.cells.remove(self.row);
                        self.cells.insert(bottom, self.blank_row());
                    }
                }
            }
            'P' => {
                let count = self.param(&numeric, 0, 1) as usize;
                let row = &mut self.cells[self.row];
                let end = row.len().min(self.col + count);
                row.drain(self.col..end);
                while row.len() < self.cols {
                    row.push(Cell::default());
                }
            }
            '@' => {
                let count = self.param(&numeric, 0, 1) as usize;
                let row = &mut self.cells[self.row];
                for _ in 0..count {
                    row.insert(self.col.min(row.len()), Cell::default());
                }
                row.truncate(self.cols);
            }
            'S' => {
                let count = self.param(&numeric, 0, 1) as usize;
                let top = self.scroll_top.min(self.rows - 1);
                let bottom = self.scroll_bottom.min(self.rows - 1);
                self.scroll_up_region(top, bottom, count);
            }
            'T' => {
                let count = self.param(&numeric, 0, 1) as usize;
                let top = self.scroll_top.min(self.rows - 1);
                let bottom = self.scroll_bottom.min(self.rows - 1);
                self.scroll_down_region(top, bottom, count);
            }
            'X' => {
                let count = self.param(&numeric, 0, 1) as usize;
                for col in self.col..(self.col + count).min(self.cols) {
                    self.cells[self.row][col] = Cell::default();
                }
            }
            'Z' => {
                let count = self.param(&numeric, 0, 1) as usize;
                for _ in 0..count {
                    if self.col == 0 {
                        break;
                    }
                    self.col = self.col.saturating_sub(1);
                    while self.col > 0 && self.col % 8 != 0 {
                        self.col -= 1;
                    }
                }
            }
            'b' => {
                let count = self.param(&numeric, 0, 1) as usize;
                if let Some(ch) = self.last_char {
                    for _ in 0..count {
                        self.put_char(ch);
                    }
                }
            }
            'd' => {
                self.row = (self.param(&numeric, 0, 1) as usize - 1).min(self.rows - 1);
            }
            's' => self.save_cursor(),
            'u' => self.restore_cursor(),
            'r' => {
                let top = self.param(&numeric, 0, 1) as usize - 1;
                let bottom = self.param(&numeric, 1, self.rows as i32) as usize - 1;
                let (top, bottom) = (top.min(self.rows - 1), bottom.min(self.rows - 1));
                if top < bottom {
                    self.scroll_top = top;
                    self.scroll_bottom = bottom;
                } else {
                    self.scroll_top = 0;
                    self.scroll_bottom = self.rows - 1;
                }
                self.row = 0;
                self.col = 0;
            }
            'q' => {
                let param = self.param(&numeric, 0, 0);
                let (style, blinking) = match param {
                    0 | 1 => (TerminalCursorStyle::Block, true),
                    2 => (TerminalCursorStyle::Block, false),
                    3 => (TerminalCursorStyle::Underline, true),
                    4 => (TerminalCursorStyle::Underline, false),
                    5 => (TerminalCursorStyle::Bar, true),
                    6 => (TerminalCursorStyle::Bar, false),
                    _ => return,
                };
                self.cursor_style = style;
                self.cursor_blinking = blinking;
            }
            'h' | 'l' if private_mode => {
                self.handle_private_mode(final_char == 'h', &numeric);
            }
            'm' => self.apply_sgr(&raw),
            'h' | 'l' | 'n' | 'c' | 't' => {}
            _ => {}
        }
    }

    fn apply_sgr(&mut self, raw: &str) {
        let params: Vec<i32> = if raw.is_empty() {
            vec![0]
        } else {
            raw.split(';')
                .map(|part| {
                    part.split(':')
                        .next()
                        .unwrap_or("")
                        .parse::<i32>()
                        .unwrap_or(0)
                })
                .collect()
        };
        let mut index = 0;
        while index < params.len() {
            match params[index] {
                0 => self.style = CellStyle::default(),
                1 => self.style.bold = true,
                2 => self.style.dim = true,
                3 => self.style.italic = true,
                4 => self.style.underline = true,
                7 => self.style.inverse = true,
                22 => {
                    self.style.bold = false;
                    self.style.dim = false;
                }
                23 => self.style.italic = false,
                24 => self.style.underline = false,
                27 => self.style.inverse = false,
                39 => self.style.foreground = None,
                49 => self.style.background = None,
                code @ 30..=37 => {
                    self.style.foreground = Some(TerminalColor::Indexed {
                        index: (code - 30) as u8,
                    });
                }
                code @ 40..=47 => {
                    self.style.background = Some(TerminalColor::Indexed {
                        index: (code - 40) as u8,
                    });
                }
                code @ 90..=97 => {
                    self.style.foreground = Some(TerminalColor::Indexed {
                        index: (code - 90 + 8) as u8,
                    });
                }
                code @ 100..=107 => {
                    self.style.background = Some(TerminalColor::Indexed {
                        index: (code - 100 + 8) as u8,
                    });
                }
                code @ (38 | 48) => {
                    let foreground = code == 38;
                    let mut consumed = 1;
                    if let Some(mode) = params.get(index + 1) {
                        let color = match mode {
                            5 => params.get(index + 2).map(|value| {
                                consumed = 3;
                                TerminalColor::Indexed {
                                    index: (*value).clamp(0, 255) as u8,
                                }
                            }),
                            2 => {
                                let (r, g, b) = (
                                    params.get(index + 2),
                                    params.get(index + 3),
                                    params.get(index + 4),
                                );
                                match (r, g, b) {
                                    (Some(r), Some(g), Some(b)) => {
                                        consumed = 5;
                                        Some(TerminalColor::Rgb {
                                            r: (*r).clamp(0, 255) as u8,
                                            g: (*g).clamp(0, 255) as u8,
                                            b: (*b).clamp(0, 255) as u8,
                                        })
                                    }
                                    _ => None,
                                }
                            }
                            _ => None,
                        };
                        if let Some(color) = color {
                            if foreground {
                                self.style.foreground = Some(color);
                            } else {
                                self.style.background = Some(color);
                            }
                        }
                    }
                    index += consumed;
                    continue;
                }
                _ => {}
            }
            index += 1;
        }
    }

    fn feed_char(&mut self, ch: char) {
        match self.state {
            ParserState::Osc => {
                if self.osc_escaped {
                    self.osc_escaped = false;
                    if ch == '\\' {
                        self.state = ParserState::Ground;
                        return;
                    }
                }
                if ch == '\x07' {
                    self.state = ParserState::Ground;
                } else if ch == '\x1b' {
                    self.osc_escaped = true;
                }
                return;
            }
            ParserState::Escape => {
                match ch {
                    '[' => {
                        self.state = ParserState::Csi;
                        self.csi.clear();
                    }
                    ']' => {
                        self.state = ParserState::Osc;
                        self.osc_escaped = false;
                    }
                    '(' | ')' | '*' | '+' | '-' | '.' | '/' => {
                        self.state = ParserState::EscapeIntermediate;
                    }
                    '7' => {
                        self.save_cursor();
                        self.state = ParserState::Ground;
                    }
                    '8' => {
                        self.restore_cursor();
                        self.state = ParserState::Ground;
                    }
                    'D' => {
                        self.next_line();
                        self.state = ParserState::Ground;
                    }
                    'E' => {
                        self.col = 0;
                        self.next_line();
                        self.state = ParserState::Ground;
                    }
                    'M' => {
                        self.reverse_index();
                        self.state = ParserState::Ground;
                    }
                    'c' => {
                        self.reset_terminal();
                        self.state = ParserState::Ground;
                    }
                    '\x1b' => {}
                    _ => self.state = ParserState::Ground,
                }
                return;
            }
            ParserState::EscapeIntermediate => {
                self.state = ParserState::Ground;
                return;
            }
            ParserState::Csi => {
                if ch == '\x1b' {
                    self.state = ParserState::Escape;
                    self.csi.clear();
                } else if ch.is_ascii_digit()
                    || matches!(ch, ';' | '?' | '>' | '!' | ' ' | ':' | '<' | '=')
                {
                    if self.csi.len() < 64 {
                        self.csi.push(ch);
                    }
                } else if ch.is_ascii_alphabetic()
                    || matches!(ch, '@' | '`' | '~' | '{' | '|' | '}')
                {
                    self.handle_csi(ch);
                    self.state = ParserState::Ground;
                } else if ch == '\x07' {
                    self.state = ParserState::Ground;
                }
                return;
            }
            ParserState::Ground => {}
        }
        match ch {
            '\x1b' => self.state = ParserState::Escape,
            '\r' => self.col = 0,
            '\n' => self.next_line(),
            '\x08' => self.col = self.col.saturating_sub(1),
            '\t' => {
                let next = ((self.col / 8) + 1) * 8;
                self.col = next.min(self.cols - 1);
            }
            '\x07' | '\x0c' | '\x0b' => {}
            ch if ch >= ' ' => self.put_char(ch),
            _ => {}
        }
    }

    pub fn feed_str(&mut self, text: &str) {
        for ch in text.chars() {
            self.feed_char(ch);
        }
    }

    pub fn lines(&self) -> Vec<String> {
        self.cells.iter().map(|row| row_text(row)).collect()
    }

    pub fn scrollback(&self) -> Vec<String> {
        self.history.iter().map(|row| row_text(row)).collect()
    }

    pub fn styled_lines(&self) -> Vec<TerminalStyledLine> {
        self.cells.iter().map(|row| styled_row(row)).collect()
    }

    pub fn styled_scrollback(&self) -> Vec<TerminalStyledLine> {
        self.history.iter().map(|row| styled_row(row)).collect()
    }

    pub fn cursor(&self) -> (u16, u16) {
        (
            self.row.min(u16::MAX as usize) as u16,
            self.col.min(u16::MAX as usize) as u16,
        )
    }

    pub fn cursor_state(&self) -> (u16, u16, bool, TerminalCursorStyle, bool) {
        (
            self.row.min(u16::MAX as usize) as u16,
            self.col.min(u16::MAX as usize) as u16,
            self.cursor_visible,
            self.cursor_style,
            self.cursor_blinking,
        )
    }
}

fn row_text(row: &[Cell]) -> String {
    row.iter()
        .map(|cell| cell.ch)
        .collect::<String>()
        .trim_end_matches(' ')
        .to_string()
}

fn styled_row(row: &[Cell]) -> TerminalStyledLine {
    let content_len = row
        .iter()
        .rposition(|cell| cell.ch != ' ')
        .map_or(0, |index| index + 1);
    let mut runs = Vec::new();
    let mut start = 0;
    while start < content_len {
        let style = row[start].style;
        let mut end = start + 1;
        while end < content_len && row[end].style == style {
            end += 1;
        }
        if style != CellStyle::default() {
            runs.push(TerminalStyleRun {
                start: start.min(u16::MAX as usize) as u16,
                length: (end - start).min(u16::MAX as usize) as u16,
                foreground: style.foreground,
                background: style.background,
                bold: style.bold,
                dim: style.dim,
                italic: style.italic,
                underline: style.underline,
                inverse: style.inverse,
            });
        }
        start = end;
    }
    TerminalStyledLine { runs }
}

struct TerminalShared {
    screen: TerminalScreen,
    running: bool,
    exit_code: Option<i32>,
    revision: u64,
    pending_utf8: Vec<u8>,
}

impl TerminalShared {
    fn feed_bytes(&mut self, bytes: &[u8]) {
        self.pending_utf8.extend_from_slice(bytes);
        loop {
            match std::str::from_utf8(&self.pending_utf8) {
                Ok(text) => {
                    let text = text.to_string();
                    self.pending_utf8.clear();
                    self.screen.feed_str(&text);
                    break;
                }
                Err(error) => {
                    let valid = error.valid_up_to();
                    if valid > 0 {
                        let text = std::str::from_utf8(&self.pending_utf8[..valid])
                            .unwrap_or_default()
                            .to_string();
                        self.pending_utf8.drain(..valid);
                        self.screen.feed_str(&text);
                    }
                    if let Some(invalid) = error.error_len() {
                        self.pending_utf8.drain(..invalid);
                        self.screen.feed_str("\u{fffd}");
                    } else {
                        break;
                    }
                }
            }
        }
        if self.pending_utf8.len() > 8 {
            self.pending_utf8.clear();
        }
    }
}

enum SessionCommand {
    Input(String),
    Resize { cols: u16, rows: u16 },
    Kill,
}

struct TerminalSession {
    info: TerminalSessionInfo,
    shared: Arc<Mutex<TerminalShared>>,
    commands: mpsc::UnboundedSender<SessionCommand>,
}

#[derive(Default)]
pub struct TerminalManager {
    sessions: HashMap<String, TerminalSession>,
}

fn shell_spec(profile: Option<&str>) -> Result<(String, Vec<String>, String), String> {
    let raw = profile.map(str::trim).filter(|value| !value.is_empty());
    if let Some(value) = raw
        && let Some((prefix, distro)) = value.split_once(':')
        && prefix.eq_ignore_ascii_case("wsl")
    {
        let distro = distro.trim();
        if distro.is_empty() {
            return Err("shell profile wsl is missing a distribution name".into());
        }
        if cfg!(windows) {
            return Ok((
                "wsl.exe".into(),
                vec!["--distribution".into(), distro.into()],
                format!("wsl:{distro}"),
            ));
        }
        return Err("shell profile wsl is unavailable on this platform".into());
    }
    let requested = raw.map(str::to_ascii_lowercase).unwrap_or_else(|| {
        if cfg!(windows) {
            "powershell".to_string()
        } else {
            "sh".to_string()
        }
    });
    match requested.as_str() {
        "powershell" | "powershell.exe" => {
            if cfg!(windows) {
                Ok((
                    "powershell.exe".into(),
                    vec!["-NoLogo".into()],
                    "powershell".into(),
                ))
            } else {
                Err("shell profile powershell is unavailable on this platform".into())
            }
        }
        "pwsh" | "pwsh.exe" => Ok(("pwsh".into(), vec!["-NoLogo".into()], "pwsh".into())),
        "cmd" | "cmd.exe" => {
            if cfg!(windows) {
                Ok(("cmd.exe".into(), vec![], "cmd".into()))
            } else {
                Err("shell profile cmd is unavailable on this platform".into())
            }
        }
        "bash" => Ok(("bash".into(), vec![], "bash".into())),
        "sh" => Ok(("sh".into(), vec![], "sh".into())),
        other => Err(format!("unsupported shell profile: {other}")),
    }
}

fn executable_in_path(name: &str) -> bool {
    let Some(paths) = std::env::var_os("PATH") else {
        return false;
    };
    for dir in std::env::split_paths(&paths) {
        #[cfg(windows)]
        {
            for extension in ["exe", "cmd", "bat"] {
                if dir.join(format!("{name}.{extension}")).is_file() {
                    return true;
                }
            }
        }
        #[cfg(not(windows))]
        {
            if dir.join(name).is_file() {
                return true;
            }
        }
    }
    false
}

/// Detect shell profiles that can actually be launched on this platform.
pub fn available_shell_profiles() -> Vec<String> {
    let mut profiles = Vec::new();
    #[cfg(windows)]
    {
        if executable_in_path("powershell") {
            profiles.push("powershell".into());
        }
        if executable_in_path("pwsh") {
            profiles.push("pwsh".into());
        }
        if executable_in_path("cmd") {
            profiles.push("cmd".into());
        }
    }
    #[cfg(not(windows))]
    {
        if executable_in_path("bash") {
            profiles.push("bash".into());
        }
        if executable_in_path("pwsh") {
            profiles.push("pwsh".into());
        }
        if executable_in_path("sh") {
            profiles.push("sh".into());
        }
    }
    profiles
}

fn default_cwd() -> String {
    if let Ok(path) = std::env::current_dir() {
        return path.to_string_lossy().into_owned();
    }
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        return std::path::PathBuf::from(home)
            .to_string_lossy()
            .into_owned();
    }
    ".".into()
}

impl TerminalManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn create(
        &mut self,
        request: &TerminalCreateRequest,
    ) -> Result<TerminalSessionInfo, String> {
        let (program, args, shell) = shell_spec(request.shell.as_deref())?;
        let cwd = request
            .cwd
            .as_deref()
            .filter(|path| Path::new(path).is_dir())
            .map(ToOwned::to_owned)
            .unwrap_or_else(default_cwd);
        let cols = request.cols.unwrap_or(80).clamp(20, 300);
        let rows = request.rows.unwrap_or(24).clamp(4, 120);
        let config = PtyConfig::builder()
            .working_directory(cwd.clone())
            .window_size(cols, rows)
            .env("TERM", "xterm-256color")
            .build();
        let (mut master, mut child) = NativePtySystem::spawn(program, args, &config)
            .await
            .map_err(|error| format!("spawn terminal: {error}"))?;
        let session_id = format!(
            "term-{}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0),
            NEXT_SESSION.fetch_add(1, Ordering::Relaxed)
        );
        let shared = Arc::new(Mutex::new(TerminalShared {
            screen: TerminalScreen::new(rows as usize, cols as usize),
            running: true,
            exit_code: None,
            revision: 1,
            pending_utf8: Vec::new(),
        }));
        let (tx, mut rx) = mpsc::unbounded_channel();
        let task_shared = Arc::clone(&shared);
        tokio::spawn(async move {
            let mut buffer = [0u8; 4096];
            loop {
                tokio::select! {
                    read = master.read(&mut buffer) => {
                        match read {
                            Ok(0) | Err(_) => break,
                            Ok(count) => {
                                if let Ok(mut shared) = task_shared.lock() {
                                    shared.feed_bytes(&buffer[..count]);
                                    shared.revision = shared.revision.wrapping_add(1);
                                }
                            }
                        }
                    }
                    command = rx.recv() => {
                        match command {
                            Some(SessionCommand::Input(data)) => {
                                if master.write_all(data.as_bytes()).await.is_err() {
                                    break;
                                }
                            }
                            Some(SessionCommand::Resize { cols, rows }) => {
                                let _ = master.resize(WindowSize::new(cols, rows));
                                if let Ok(mut shared) = task_shared.lock() {
                                    shared.screen.resize(rows as usize, cols as usize);
                                    shared.revision = shared.revision.wrapping_add(1);
                                }
                            }
                            Some(SessionCommand::Kill) | None => {
                                let _ = child.kill();
                                break;
                            }
                        }
                    }
                    _ = tokio::time::sleep(Duration::from_millis(250)) => {
                        if let Ok(Some(_)) = child.try_wait() {
                            break;
                        }
                    }
                }
            }
            if let Ok(mut shared) = task_shared.lock() {
                shared.running = false;
                shared.exit_code = child
                    .try_wait()
                    .ok()
                    .flatten()
                    .and_then(|status| status.code());
                shared.revision = shared.revision.wrapping_add(1);
            }
        });
        let info = TerminalSessionInfo {
            session_id: session_id.clone(),
            shell,
            cwd,
            cols,
            rows,
            running: true,
            exit_code: None,
        };
        self.sessions.insert(
            session_id.clone(),
            TerminalSession {
                info: info.clone(),
                shared,
                commands: tx,
            },
        );
        Ok(info)
    }

    fn session_snapshot(&self, session: &TerminalSession) -> TerminalSnapshot {
        let (
            running,
            exit_code,
            revision,
            lines,
            scrollback,
            styled_lines,
            styled_scrollback,
            cursor_row,
            cursor_col,
            cursor_visible,
            cursor_style,
            cursor_blinking,
        ) = {
            let shared = session.shared.lock().expect("terminal state");
            let (cursor_row, cursor_col, cursor_visible, cursor_style, cursor_blinking) =
                shared.screen.cursor_state();
            (
                shared.running,
                shared.exit_code,
                shared.revision,
                shared.screen.lines(),
                shared.screen.scrollback(),
                shared.screen.styled_lines(),
                shared.screen.styled_scrollback(),
                cursor_row,
                cursor_col,
                cursor_visible,
                cursor_style,
                cursor_blinking,
            )
        };
        TerminalSnapshot {
            session_id: session.info.session_id.clone(),
            revision,
            running,
            exit_code,
            cols: session.info.cols,
            rows: session.info.rows,
            lines,
            scrollback,
            styled_lines,
            styled_scrollback,
            cursor_row,
            cursor_col,
            cursor_visible,
            cursor_style,
            cursor_blinking,
        }
    }

    fn session_info(&self, session: &TerminalSession) -> TerminalSessionInfo {
        let (running, exit_code) = {
            let shared = session.shared.lock().expect("terminal state");
            (shared.running, shared.exit_code)
        };
        TerminalSessionInfo {
            running,
            exit_code,
            ..session.info.clone()
        }
    }

    pub fn snapshot(&self, session_id: &str) -> Result<TerminalSnapshot, String> {
        let session = self
            .sessions
            .get(session_id)
            .ok_or_else(|| format!("not found: terminal session {session_id}"))?;
        Ok(self.session_snapshot(session))
    }

    pub fn list(&self) -> Vec<TerminalSessionInfo> {
        let mut list: Vec<TerminalSessionInfo> = self
            .sessions
            .values()
            .map(|session| self.session_info(session))
            .collect();
        list.sort_by(|left, right| left.session_id.cmp(&right.session_id));
        list
    }

    pub fn input(&self, session_id: &str, data: &str) -> Result<bool, String> {
        let session = self
            .sessions
            .get(session_id)
            .ok_or_else(|| format!("not found: terminal session {session_id}"))?;
        if !session
            .commands
            .send(SessionCommand::Input(data.to_string()))
            .is_ok()
        {
            return Err(format!("terminal session {session_id} has ended"));
        }
        Ok(true)
    }

    pub fn resize(&mut self, session_id: &str, cols: u16, rows: u16) -> Result<bool, String> {
        let cols = cols.clamp(20, 300);
        let rows = rows.clamp(4, 120);
        let session = self
            .sessions
            .get_mut(session_id)
            .ok_or_else(|| format!("not found: terminal session {session_id}"))?;
        session.info.cols = cols;
        session.info.rows = rows;
        if session
            .commands
            .send(SessionCommand::Resize { cols, rows })
            .is_err()
        {
            return Err(format!("terminal session {session_id} has ended"));
        }
        Ok(true)
    }

    pub fn kill(&mut self, session_id: &str) -> Result<bool, String> {
        let session = self
            .sessions
            .get(session_id)
            .ok_or_else(|| format!("not found: terminal session {session_id}"))?;
        if session.commands.send(SessionCommand::Kill).is_err() {
            return Ok(false);
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_handles_cursor_erase_scroll_and_utf8() {
        let mut screen = TerminalScreen::new(3, 20);
        screen.feed_str("hello");
        assert_eq!(screen.lines()[0], "hello");
        screen.feed_str("\rworld");
        assert_eq!(screen.lines()[0], "world");
        screen.feed_str("\x1b[2;3H!\x1b[K");
        assert_eq!(screen.lines()[1], "  !");
        screen.feed_str("\r\n\r\n\r\nline4");
        assert_eq!(screen.lines()[2], "line4");
        screen.resize(2, 10);
        assert_eq!(screen.lines().len(), 2);
    }

    #[test]
    fn scrollback_keeps_scrolled_rows_oldest_first_and_bounds_history() {
        let mut screen = TerminalScreen::new(2, 10);
        screen.feed_str("one\r\ntwo\r\nthree");
        assert_eq!(screen.lines(), vec!["two", "three"]);
        assert_eq!(screen.scrollback(), vec!["one"]);

        // Clearing the visible screen keeps history, as does a resize.
        screen.feed_str("\x1b[2J");
        assert_eq!(screen.scrollback(), vec!["one"]);
        screen.resize(4, 20);
        assert_eq!(screen.scrollback(), vec!["one"]);

        let mut bounded = TerminalScreen::new(2, 10);
        let mut input = String::new();
        for index in 0..(SCROLLBACK_LINES + 5) {
            input.push_str(&format!("L{index}\r\n"));
        }
        bounded.feed_str(&input);
        let history = bounded.scrollback();
        assert_eq!(history.len(), SCROLLBACK_LINES);
        let first: u32 = history[0][1..].parse().unwrap();
        let last: u32 = history[SCROLLBACK_LINES - 1][1..].parse().unwrap();
        assert_eq!(last - first + 1, SCROLLBACK_LINES as u32);
    }

    #[test]
    fn screen_records_sgr_colors_attributes_reset_and_styled_scrollback() {
        let mut screen = TerminalScreen::new(2, 16);
        screen.feed_str("\x1b[1;2;3;4;31;44mhi\x1b[0m there");
        let lines = screen.styled_lines();
        assert_eq!(lines[0].runs.len(), 1);
        let run = &lines[0].runs[0];
        assert_eq!((run.start, run.length), (0, 2));
        assert_eq!(run.foreground, Some(TerminalColor::Indexed { index: 1 }));
        assert_eq!(run.background, Some(TerminalColor::Indexed { index: 4 }));
        assert!(run.bold && run.dim && run.italic && run.underline);
        assert!(!run.inverse);

        screen.feed_str("\r\n\x1b[38;2;1;2;3;48;5;196;7mX\x1b[27mY");
        let lines = screen.styled_lines();
        let inverse = &lines[1].runs[0];
        assert_eq!(
            inverse.foreground,
            Some(TerminalColor::Rgb { r: 1, g: 2, b: 3 })
        );
        assert_eq!(
            inverse.background,
            Some(TerminalColor::Indexed { index: 196 })
        );
        assert!(inverse.inverse);
        let plain = &lines[1].runs[1];
        assert_eq!((plain.start, plain.length), (1, 1));
        assert!(!plain.inverse);
        assert_eq!(
            plain.foreground,
            Some(TerminalColor::Rgb { r: 1, g: 2, b: 3 })
        );
        assert_eq!(
            plain.background,
            Some(TerminalColor::Indexed { index: 196 })
        );

        screen.feed_str("\r\nscroll");
        assert_eq!(screen.scrollback(), vec!["hi there"]);
        let scrolled = screen.styled_scrollback();
        assert_eq!(
            scrolled[0].runs[0].foreground,
            Some(TerminalColor::Indexed { index: 1 })
        );
        assert_eq!(scrolled[0].runs[0].length, 2);
    }

    #[test]
    fn screen_resets_sgr_with_empty_and_bright_color_codes() {
        let mut screen = TerminalScreen::new(1, 8);
        screen.feed_str("\x1b[91;102mR\x1b[;39;49mN");
        let runs = &screen.styled_lines()[0].runs;
        assert_eq!(runs.len(), 1);
        assert_eq!(
            runs[0].foreground,
            Some(TerminalColor::Indexed { index: 9 })
        );
        assert_eq!(
            runs[0].background,
            Some(TerminalColor::Indexed { index: 10 })
        );
        assert_eq!((runs[0].start, runs[0].length), (0, 1));
    }

    #[test]
    fn available_shell_profiles_are_supported_and_unique() {
        let profiles = available_shell_profiles();
        let mut seen = std::collections::BTreeSet::new();
        for profile in &profiles {
            assert!(seen.insert(profile.clone()), "duplicate profile: {profile}");
            assert!(
                ["powershell", "pwsh", "cmd", "bash", "sh"].contains(&profile.as_str())
                    || profile.starts_with("wsl:"),
                "unsupported profile advertised: {profile}"
            );
            assert!(
                shell_spec(Some(profile)).is_ok(),
                "advertised profile cannot be launched: {profile}"
            );
        }
    }

    #[test]
    fn wsl_profiles_preserve_distro_case_and_reject_empty_names() {
        assert!(shell_spec(Some("wsl:")).is_err());
        assert!(shell_spec(Some("wsl:   ")).is_err());
        #[cfg(windows)]
        {
            let (program, args, id) = shell_spec(Some("wsl:Ubuntu-26.04")).unwrap();
            assert_eq!(program, "wsl.exe");
            assert_eq!(args, vec!["--distribution", "Ubuntu-26.04"]);
            assert_eq!(id, "wsl:Ubuntu-26.04");
        }
        #[cfg(not(windows))]
        assert!(shell_spec(Some("wsl:Ubuntu-26.04")).is_err());
    }

    #[test]
    fn screen_handles_alternate_screen_scroll_regions_cursor_and_common_sequences() {
        let mut screen = TerminalScreen::new(4, 8);
        screen.feed_str("L0\r\nL1\r\nL2\r\nL3");
        assert_eq!(screen.lines()[..4], ["L0", "L1", "L2", "L3"]);

        // Scroll region 2..3 only moves rows inside the region.
        screen.feed_str("\x1b[2;3r\x1b[2;1H\x1b[S");
        assert_eq!(screen.lines()[..4], ["L0", "L2", "", "L3"]);
        screen.feed_str("\x1b[T");
        assert_eq!(screen.lines()[..4], ["L0", "", "L2", "L3"]);
        screen.feed_str("\x1b[r");

        // Cursor visibility, DECSCUSR shapes, save/restore and repeat.
        let (_, _, visible, style, blinking) = screen.cursor_state();
        assert!(visible);
        assert_eq!(style, TerminalCursorStyle::Block);
        assert!(blinking);
        screen.feed_str("\x1b[?25l");
        assert!(!screen.cursor_state().2);
        screen.feed_str("\x1b[?25h\x1b[4 q");
        assert_eq!(screen.cursor_state().3, TerminalCursorStyle::Underline);
        assert!(!screen.cursor_state().4);
        screen.feed_str("\x1b[5 q");
        assert_eq!(screen.cursor_state().3, TerminalCursorStyle::Bar);
        assert!(screen.cursor_state().4);
        screen.feed_str("\x1b[2 q");
        assert_eq!(screen.cursor_state().3, TerminalCursorStyle::Block);
        assert!(!screen.cursor_state().4);
        screen.feed_str("\x1b[1;3H\x1b7\x1b[4;1H\x1b8x\x1b[3b");
        assert_eq!(screen.lines()[0], "L0xxxx");
        assert_eq!(screen.cursor(), (0, 6));

        // Alternate screen preserves the primary grid and history.
        let mut alt = TerminalScreen::new(3, 8);
        alt.feed_str("MAIN\r\nLINE2");
        let primary_cursor = alt.cursor();
        alt.feed_str("\x1b[?1049h");
        assert_eq!(alt.lines(), ["", "", ""]);
        alt.feed_str("ALT");
        assert_eq!(alt.lines()[0], "ALT");
        assert!(alt.scrollback().is_empty());
        for _ in 0..6 {
            alt.feed_str("\r\n");
        }
        assert!(
            alt.scrollback().is_empty(),
            "alternate screen must not pollute primary scrollback"
        );
        alt.feed_str("\x1b[?1049l");
        assert_eq!(alt.lines()[0], "MAIN");
        assert_eq!(alt.lines()[1], "LINE2");
        assert_eq!(alt.cursor(), primary_cursor);

        // Reverse index at the top scrolls down inside the region.
        let mut rev = TerminalScreen::new(3, 8);
        rev.feed_str("A\r\nB\r\nC");
        rev.feed_str("\x1b[1;1H\x1bM");
        assert_eq!(rev.lines(), ["", "A", "B"]);
    }

    #[tokio::test]
    async fn real_pty_echoes_input_and_kill_terminates() {
        let mut manager = TerminalManager::new();
        let shell = if cfg!(windows) { "cmd" } else { "sh" };
        let info = manager
            .create(&TerminalCreateRequest {
                shell: Some(shell.into()),
                cwd: None,
                cols: Some(80),
                rows: Some(24),
            })
            .await
            .unwrap();
        assert!(info.running);
        manager
            .input(&info.session_id, "echo adlo-pty-ok\r\n")
            .unwrap();
        let deadline = tokio::time::Instant::now() + Duration::from_secs(8);
        let mut found = false;
        loop {
            let snapshot = manager.snapshot(&info.session_id).unwrap();
            if snapshot
                .lines
                .iter()
                .any(|line| line.contains("adlo-pty-ok"))
            {
                found = true;
                break;
            }
            if tokio::time::Instant::now() >= deadline {
                break;
            }
            tokio::time::sleep(Duration::from_millis(80)).await;
        }
        assert!(
            found,
            "real PTY output was not observed: {:?}",
            manager.snapshot(&info.session_id).unwrap().lines
        );
        assert!(manager.resize(&info.session_id, 100, 30).unwrap());
        assert!(manager.kill(&info.session_id).unwrap());
        let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
        loop {
            if !manager.snapshot(&info.session_id).unwrap().running {
                break;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "kill did not terminate session"
            );
            tokio::time::sleep(Duration::from_millis(60)).await;
        }
        assert_eq!(manager.list().len(), 1);
    }
}
