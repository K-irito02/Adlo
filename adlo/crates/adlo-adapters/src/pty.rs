//! Real PTY session adapter with a compact VT screen model.
//!
//! `rust-pty` provides the native ConPTY/Unix PTY; this module owns session
//! lifecycle, a bounded screen buffer with bounded scrollback for Rune
//! snapshots, and a small ANSI command subset sufficient for interactive
//! shells. Full VT compatibility, colors and cursor styling remain later
//! terminal slices.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use adlo_protocol::{
    TerminalColor, TerminalCreateRequest, TerminalCursorStyle, TerminalEvent, TerminalEventRecord,
    TerminalEventsResponse, TerminalHyperlinkLine, TerminalHyperlinkRun, TerminalKeyRequest,
    TerminalMouseRequest, TerminalPasteRequest, TerminalSessionInfo, TerminalSnapshot,
    TerminalStyleRun, TerminalStyledLine,
};
use rust_pty::{NativePtySystem, PtyConfig, PtyMaster, PtySystem, WindowSize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc;

#[path = "terminal_input.rs"]
mod terminal_input;

pub use terminal_input::{
    MouseEncoding, MouseTrackingMode, TerminalModes, encode_terminal_key, encode_terminal_mouse,
    encode_terminal_paste,
};

static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);

/// Matches the legacy terminal emulator's scrollback capacity.
pub const SCROLLBACK_LINES: usize = 5000;
/// Maximum number of transient events retained per session for polling.
pub const TERMINAL_EVENT_LOG_LIMIT: usize = 256;
/// Maximum OSC payload characters buffered before parsing/truncation.
const OSC_BUFFER_LIMIT: usize = 16 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ParserState {
    Ground,
    Escape,
    EscapeIntermediate,
    Csi,
    Osc,
    Dcs,
    Apc,
    Sos,
    Pm,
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
    hyperlink: Option<u32>,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            ch: ' ',
            style: CellStyle::default(),
            hyperlink: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct HyperlinkDef {
    uri: String,
    id: Option<String>,
}

#[derive(Debug)]
struct SavedMainScreen {
    cells: Vec<Vec<Cell>>,
    row: usize,
    col: usize,
    saved: (usize, usize),
    saved_style: CellStyle,
}

/// Compact screen grid: cursor movement, line wrapping, scroll, erase, SGR
/// colors and text attributes, alternate screen, scroll regions, cursor
/// visibility/style, DEC/ANSI input modes, OSC metadata/hyperlinks, query
/// replies, plus a bounded scrollback of rows that leave the top of the
/// primary screen.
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
    osc: String,
    string_escaped: bool,
    cursor_visible: bool,
    cursor_style: TerminalCursorStyle,
    cursor_blinking: bool,
    scroll_top: usize,
    scroll_bottom: usize,
    alternate: Option<SavedMainScreen>,
    last_char: Option<char>,
    modes: TerminalModes,
    kitty_stack: Vec<u32>,
    title: String,
    cwd: String,
    mouse_shape: Option<String>,
    foreground_color: Option<TerminalColor>,
    background_color: Option<TerminalColor>,
    cursor_color: Option<TerminalColor>,
    palette: BTreeMap<u8, TerminalColor>,
    hyperlink_table: Vec<HyperlinkDef>,
    active_hyperlink: Option<u32>,
    replies: Vec<u8>,
    event_log: VecDeque<TerminalEventRecord>,
    event_seq: u64,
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
            osc: String::new(),
            string_escaped: false,
            cursor_visible: true,
            cursor_style: TerminalCursorStyle::Block,
            cursor_blinking: true,
            scroll_top: 0,
            scroll_bottom: rows - 1,
            alternate: None,
            last_char: None,
            modes: TerminalModes::default(),
            kitty_stack: Vec::new(),
            title: String::new(),
            cwd: String::new(),
            mouse_shape: None,
            foreground_color: None,
            background_color: None,
            cursor_color: None,
            palette: BTreeMap::new(),
            hyperlink_table: Vec::new(),
            active_hyperlink: None,
            replies: Vec::new(),
            event_log: VecDeque::new(),
            event_seq: 0,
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
            if self.modes.auto_wrap {
                self.col = 0;
                self.next_line();
            } else {
                self.col = self.cols - 1;
            }
        }
        let col = self.col.min(self.cols - 1);
        if self.modes.insert {
            let row = &mut self.cells[self.row];
            row.insert(col, Cell::default());
            row.truncate(self.cols);
        }
        self.cells[self.row][col] = Cell {
            ch,
            style: self.style,
            hyperlink: self.active_hyperlink,
        };
        self.last_char = Some(ch);
        if self.modes.auto_wrap {
            self.col += 1;
            if self.col >= self.cols {
                self.col = 0;
                self.next_line();
            }
        } else if self.col + 1 < self.cols {
            self.col += 1;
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
        self.modes = TerminalModes::default();
        self.kitty_stack.clear();
        self.title.clear();
        self.cwd.clear();
        self.mouse_shape = None;
        self.foreground_color = None;
        self.background_color = None;
        self.cursor_color = None;
        self.palette.clear();
        self.active_hyperlink = None;
    }

    fn handle_private_mode(&mut self, set: bool, codes: &[i32]) {
        for &code in codes {
            match code {
                1 => self.modes.application_cursor = set,
                4 => self.modes.insert = set,
                6 => {
                    self.modes.origin = set;
                    self.row = if set { self.scroll_top } else { 0 };
                    self.col = 0;
                }
                7 => self.modes.auto_wrap = set,
                9 => self.update_mouse_tracking(set, MouseTrackingMode::X10),
                12 => self.cursor_blinking = set,
                25 => self.cursor_visible = set,
                47 | 1047 | 1049 => {
                    if set {
                        self.enter_alternate_screen(code == 1049);
                    } else {
                        self.leave_alternate_screen();
                    }
                }
                1000 => self.update_mouse_tracking(set, MouseTrackingMode::Normal),
                1002 => self.update_mouse_tracking(set, MouseTrackingMode::Button),
                1003 => self.update_mouse_tracking(set, MouseTrackingMode::Any),
                1004 => self.modes.focus_reporting = set,
                1005 => self.update_mouse_encoding(set, MouseEncoding::Utf8),
                1006 => self.update_mouse_encoding(set, MouseEncoding::Sgr),
                1015 => self.update_mouse_encoding(set, MouseEncoding::Urxvt),
                1016 => self.update_mouse_encoding(set, MouseEncoding::SgrPixels),
                1048 => {
                    if set {
                        self.save_cursor();
                    } else {
                        self.restore_cursor();
                    }
                }
                2004 => self.modes.bracketed_paste = set,
                2026 => self.modes.synchronized_output = set,
                9001 => self.modes.win32_input = set,
                _ => {}
            }
        }
    }

    fn update_mouse_tracking(&mut self, set: bool, mode: MouseTrackingMode) {
        if set {
            self.modes.mouse_tracking = mode;
        } else if self.modes.mouse_tracking == mode {
            self.modes.mouse_tracking = MouseTrackingMode::None;
        }
    }

    fn update_mouse_encoding(&mut self, set: bool, encoding: MouseEncoding) {
        if set {
            self.modes.mouse_encoding = encoding;
        } else if self.modes.mouse_encoding == encoding {
            self.modes.mouse_encoding = MouseEncoding::Default;
        }
    }

    fn handle_ansi_mode(&mut self, set: bool, codes: &[i32]) {
        for &code in codes {
            if code == 4 {
                self.modes.insert = set;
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

    fn row_min(&self) -> usize {
        if self.modes.origin {
            self.scroll_top.min(self.rows - 1)
        } else {
            0
        }
    }

    fn row_max(&self) -> usize {
        if self.modes.origin {
            self.scroll_bottom.min(self.rows - 1)
        } else {
            self.rows - 1
        }
    }

    fn set_row(&mut self, row: usize) {
        let min = self.row_min();
        let max = self.row_max().max(min);
        self.row = row.clamp(min, max);
    }

    fn push_reply(&mut self, bytes: &[u8]) {
        const REPLY_LIMIT: usize = 64 * 1024;
        let remaining = REPLY_LIMIT.saturating_sub(self.replies.len());
        if remaining > 0 {
            let take = remaining.min(bytes.len());
            self.replies.extend_from_slice(&bytes[..take]);
        }
    }

    pub fn take_replies(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.replies)
    }

    fn push_event(&mut self, event: TerminalEvent) {
        self.event_seq = self.event_seq.wrapping_add(1);
        self.event_log.push_back(TerminalEventRecord {
            seq: self.event_seq,
            event,
        });
        while self.event_log.len() > TERMINAL_EVENT_LOG_LIMIT {
            self.event_log.pop_front();
        }
    }

    fn set_title(&mut self, title: String) {
        if self.title != title {
            self.title = title.clone();
            self.push_event(TerminalEvent::Title { title });
        }
    }

    fn set_cwd(&mut self, cwd: String) {
        if self.cwd != cwd {
            self.cwd = cwd.clone();
            self.push_event(TerminalEvent::Cwd { cwd });
        }
    }

    fn decrqm_status(&self, private: bool, mode: i32) -> u8 {
        let enabled = if private {
            match mode {
                1 => self.modes.application_cursor,
                4 => self.modes.insert,
                6 => self.modes.origin,
                7 => self.modes.auto_wrap,
                9 => self.modes.mouse_tracking == MouseTrackingMode::X10,
                12 => self.cursor_blinking,
                25 => self.cursor_visible,
                47 | 1047 | 1049 => self.alternate.is_some(),
                1000 => self.modes.mouse_tracking == MouseTrackingMode::Normal,
                1002 => self.modes.mouse_tracking == MouseTrackingMode::Button,
                1003 => self.modes.mouse_tracking == MouseTrackingMode::Any,
                1004 => self.modes.focus_reporting,
                1005 => self.modes.mouse_encoding == MouseEncoding::Utf8,
                1006 => self.modes.mouse_encoding == MouseEncoding::Sgr,
                1015 => self.modes.mouse_encoding == MouseEncoding::Urxvt,
                1016 => self.modes.mouse_encoding == MouseEncoding::SgrPixels,
                2004 => self.modes.bracketed_paste,
                2026 => self.modes.synchronized_output,
                9001 => self.modes.win32_input,
                _ => return 0,
            }
        } else {
            match mode {
                4 => self.modes.insert,
                _ => return 0,
            }
        };
        if enabled { 1 } else { 2 }
    }

    fn handle_csi(&mut self, final_char: char) {
        let mut raw = std::mem::take(&mut self.csi);
        let prefix = match raw.chars().next() {
            Some(ch @ ('?' | '>' | '<' | '=')) => {
                raw.remove(0);
                Some(ch)
            }
            _ => None,
        };
        let mut split = raw.len();
        for (index, ch) in raw.char_indices().rev() {
            if ('\u{20}'..='\u{2f}').contains(&ch) {
                split = index;
            } else {
                break;
            }
        }
        let (params_part, intermediates) = raw.split_at(split);
        let params_text = params_part.to_string();
        let numeric: Vec<i32> = params_part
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
        let private_mode = prefix == Some('?');

        match final_char {
            'A' => {
                let amount = self.param(&numeric, 0, 1) as usize;
                self.set_row(self.row.saturating_sub(amount));
            }
            'B' => {
                let amount = self.param(&numeric, 0, 1) as usize;
                self.set_row(self.row.saturating_add(amount));
            }
            'C' => {
                self.col = (self.col + self.param(&numeric, 0, 1) as usize).min(self.cols - 1);
            }
            'D' => self.col = self.col.saturating_sub(self.param(&numeric, 0, 1) as usize),
            'E' => {
                let amount = self.param(&numeric, 0, 1) as usize;
                self.set_row(self.row.saturating_add(amount));
                self.col = 0;
            }
            'F' => {
                let amount = self.param(&numeric, 0, 1) as usize;
                self.set_row(self.row.saturating_sub(amount));
                self.col = 0;
            }
            'G' => {
                self.col = (self.param(&numeric, 0, 1) as usize - 1).min(self.cols - 1);
            }
            'H' | 'f' => {
                let base = if self.modes.origin {
                    self.scroll_top.min(self.rows - 1)
                } else {
                    0
                };
                let row = base.saturating_add(self.param(&numeric, 0, 1) as usize - 1);
                self.set_row(row);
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
                let base = if self.modes.origin {
                    self.scroll_top.min(self.rows - 1)
                } else {
                    0
                };
                let row = base.saturating_add(self.param(&numeric, 0, 1) as usize - 1);
                self.set_row(row);
            }
            's' => self.save_cursor(),
            'u' => match prefix {
                Some('>') => {
                    let flags = numeric.first().copied().unwrap_or(0).max(0) as u32;
                    self.kitty_stack.push(self.modes.kitty_flags);
                    self.modes.kitty_flags = flags;
                }
                Some('<') => {
                    let count = self.param(&numeric, 0, 1) as usize;
                    for _ in 0..count {
                        if let Some(flags) = self.kitty_stack.pop() {
                            self.modes.kitty_flags = flags;
                        }
                    }
                }
                Some('=') => {
                    let flags = numeric.first().copied().unwrap_or(0).max(0) as u32;
                    let mode = numeric.get(1).copied().unwrap_or(1);
                    match mode {
                        2 => self.modes.kitty_flags |= flags,
                        3 => self.modes.kitty_flags &= !flags,
                        _ => self.modes.kitty_flags = flags,
                    }
                }
                Some('?') => {
                    let reply = format!("\x1b[?{}u", self.modes.kitty_flags);
                    self.push_reply(reply.as_bytes());
                }
                _ => self.restore_cursor(),
            },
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
                self.row = if self.modes.origin {
                    self.scroll_top
                } else {
                    0
                };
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
            'm' => self.apply_sgr(&params_text),
            'h' | 'l' => {
                let set = final_char == 'h';
                if private_mode {
                    self.handle_private_mode(set, &numeric);
                } else if prefix.is_none() {
                    self.handle_ansi_mode(set, &numeric);
                }
            }
            'c' => {
                if prefix == Some('>') {
                    self.push_reply(b"\x1b[>0;10;1c");
                } else if prefix.is_none() {
                    self.push_reply(b"\x1b[?1;2c");
                }
            }
            'n' => {
                if private_mode {
                    if numeric.first().copied() == Some(6) {
                        let reply = format!("\x1b[?{};{}R", self.row + 1, self.col + 1);
                        self.push_reply(reply.as_bytes());
                    }
                } else {
                    match numeric.first().copied().unwrap_or(0) {
                        5 => self.push_reply(b"\x1b[0n"),
                        6 => {
                            let reply = format!("\x1b[{};{}R", self.row + 1, self.col + 1);
                            self.push_reply(reply.as_bytes());
                        }
                        _ => {}
                    }
                }
            }
            'p' => {
                if intermediates.contains('$') {
                    let mode = numeric.first().copied().unwrap_or(0);
                    let status = self.decrqm_status(private_mode, mode);
                    let reply = if private_mode {
                        format!("\x1b[?{mode};{status}$y")
                    } else {
                        format!("\x1b[{mode};{status}$y")
                    };
                    self.push_reply(reply.as_bytes());
                }
            }
            't' => {}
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

    fn push_osc_char(&mut self, ch: char) {
        if self.osc.len() < OSC_BUFFER_LIMIT {
            self.osc.push(ch);
        }
    }

    fn finish_osc(&mut self) {
        let payload = std::mem::take(&mut self.osc);
        self.apply_osc(&payload);
    }

    fn apply_osc(&mut self, payload: &str) {
        let (code, rest) = match payload.split_once(';') {
            Some((code, rest)) => (code, Some(rest)),
            None => (payload, None),
        };
        match code {
            "0" | "2" => {
                if let Some(title) = rest {
                    let title: String = title.chars().take(512).collect();
                    self.set_title(title);
                }
            }
            "7" => {
                if let Some(cwd) = rest.and_then(parse_osc7_cwd) {
                    self.set_cwd(cwd);
                }
            }
            "9" => {
                if let Some(rest) = rest
                    && let Some((sub, value)) = rest.split_once(';')
                    && sub == "9"
                    && !value.is_empty()
                {
                    self.set_cwd(value.to_string());
                }
            }
            "4" => {
                if let Some(rest) = rest {
                    self.apply_osc4(rest);
                }
            }
            "10" | "11" | "12" => {
                if let Some(rest) = rest {
                    self.apply_osc_color_query(code, rest);
                }
            }
            "8" => {
                if let Some(rest) = rest {
                    self.apply_osc8(rest);
                }
            }
            "22" => {
                let shape = rest.unwrap_or("").trim();
                self.mouse_shape = if shape.is_empty() {
                    None
                } else if MOUSE_SHAPE_CURSORS.contains(&shape) {
                    Some(shape.to_string())
                } else {
                    Some("default".to_string())
                };
            }
            "52" => {
                let rest = rest.unwrap_or("");
                let mut parts = rest.splitn(2, ';');
                let selection = parts.next().unwrap_or("c");
                let selection = if selection.is_empty() { "c" } else { selection };
                let text = parts.next().unwrap_or("");
                self.push_event(TerminalEvent::Clipboard {
                    selection: selection.to_string(),
                    text: text.to_string(),
                });
            }
            _ => {}
        }
    }

    fn apply_osc4(&mut self, rest: &str) {
        let mut pieces = rest.split(';');
        while let Some(index_text) = pieces.next() {
            let Some(spec) = pieces.next() else {
                break;
            };
            let Ok(index) = index_text.trim().parse::<u8>() else {
                continue;
            };
            let spec = spec.trim();
            if spec == "?" {
                let color = self
                    .palette
                    .get(&index)
                    .copied()
                    .unwrap_or_else(|| default_xterm_color(index));
                let reply = format_osc_color_reply(&format!("4;{index}"), color);
                self.push_reply(reply.as_bytes());
            } else if let Some(color) = parse_color_spec(spec) {
                self.palette.insert(index, color);
            }
        }
    }

    fn apply_osc_color_query(&mut self, code: &str, rest: &str) {
        let Some(spec) = rest.split(';').next() else {
            return;
        };
        let spec = spec.trim();
        if spec == "?" {
            let color = match code {
                "10" => self.foreground_color.unwrap_or_else(default_foreground),
                "11" => self.background_color.unwrap_or_else(default_background),
                _ => self.cursor_color.unwrap_or_else(default_cursor),
            };
            let reply = format_osc_color_reply(code, color);
            self.push_reply(reply.as_bytes());
        } else if let Some(color) = parse_color_spec(spec) {
            match code {
                "10" => self.foreground_color = Some(color),
                "11" => self.background_color = Some(color),
                "12" => self.cursor_color = Some(color),
                _ => {}
            }
        }
    }

    fn apply_osc8(&mut self, rest: &str) {
        let Some((params, uri)) = rest.split_once(';') else {
            return;
        };
        if uri.is_empty() {
            self.active_hyperlink = None;
            return;
        }
        let id = params
            .split(':')
            .find_map(|part| part.strip_prefix("id="))
            .filter(|value| !value.is_empty())
            .map(ToOwned::to_owned);
        if let Some(existing) = self
            .hyperlink_table
            .iter()
            .position(|link| link.uri == uri && link.id == id)
        {
            self.active_hyperlink = Some(existing.min(u32::MAX as usize) as u32);
        } else if self.hyperlink_table.len() >= 8192 {
            // Bound the link table against hostile streams emitting unique URIs.
            self.active_hyperlink = None;
        } else {
            let index = self.hyperlink_table.len().min(u32::MAX as usize) as u32;
            self.hyperlink_table.push(HyperlinkDef {
                uri: uri.to_string(),
                id,
            });
            self.active_hyperlink = Some(index);
        }
    }

    fn feed_char(&mut self, ch: char) {
        match self.state {
            ParserState::Osc => {
                if ch == '\u{009c}' {
                    self.finish_osc();
                    self.state = ParserState::Ground;
                    return;
                }
                if self.string_escaped {
                    self.string_escaped = false;
                    if ch == '\\' {
                        self.finish_osc();
                        self.state = ParserState::Ground;
                        return;
                    }
                    self.push_osc_char('\x1b');
                }
                if ch == '\x07' {
                    self.finish_osc();
                    self.state = ParserState::Ground;
                } else if ch == '\x1b' {
                    self.string_escaped = true;
                } else {
                    self.push_osc_char(ch);
                }
                return;
            }
            ParserState::Dcs | ParserState::Apc | ParserState::Sos | ParserState::Pm => {
                if ch == '\u{009c}' {
                    self.string_escaped = false;
                    self.state = ParserState::Ground;
                    return;
                }
                if self.string_escaped {
                    self.string_escaped = false;
                    if ch == '\\' {
                        self.state = ParserState::Ground;
                        return;
                    }
                }
                if ch == '\x1b' {
                    self.string_escaped = true;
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
                        self.osc.clear();
                        self.string_escaped = false;
                    }
                    'P' => {
                        self.state = ParserState::Dcs;
                        self.string_escaped = false;
                    }
                    '_' => {
                        self.state = ParserState::Apc;
                        self.string_escaped = false;
                    }
                    'X' => {
                        self.state = ParserState::Sos;
                        self.string_escaped = false;
                    }
                    '^' => {
                        self.state = ParserState::Pm;
                        self.string_escaped = false;
                    }
                    '\\' => self.state = ParserState::Ground,
                    '(' | ')' | '*' | '+' | '-' | '.' | '/' | '#' | '%' => {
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
                    || matches!(ch, ';' | '?' | '>' | '<' | '=' | ':')
                    || ('\u{20}'..='\u{2f}').contains(&ch)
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
            '\u{009b}' => {
                self.state = ParserState::Csi;
                self.csi.clear();
            }
            '\u{009d}' => {
                self.state = ParserState::Osc;
                self.osc.clear();
                self.string_escaped = false;
            }
            '\u{0090}' => self.state = ParserState::Dcs,
            '\u{009f}' => self.state = ParserState::Apc,
            '\u{0098}' => self.state = ParserState::Sos,
            '\u{009e}' => self.state = ParserState::Pm,
            '\u{009c}' => {}
            '\r' => self.col = 0,
            '\n' => self.next_line(),
            '\x08' => self.col = self.col.saturating_sub(1),
            '\t' => {
                let next = ((self.col / 8) + 1) * 8;
                self.col = next.min(self.cols - 1);
            }
            '\x07' => self.push_event(TerminalEvent::Bell),
            '\x0c' | '\x0b' => {}
            ch if ch >= ' ' && !('\u{7f}'..='\u{9f}').contains(&ch) => self.put_char(ch),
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

    pub fn hyperlinks(&self) -> Vec<TerminalHyperlinkLine> {
        self.cells
            .iter()
            .map(|row| hyperlink_row(row, &self.hyperlink_table))
            .collect()
    }

    pub fn scrollback_hyperlinks(&self) -> Vec<TerminalHyperlinkLine> {
        self.history
            .iter()
            .map(|row| hyperlink_row(row, &self.hyperlink_table))
            .collect()
    }

    pub fn input_modes(&self) -> TerminalModes {
        self.modes
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn cwd(&self) -> &str {
        &self.cwd
    }

    pub fn mouse_shape(&self) -> Option<&str> {
        self.mouse_shape.as_deref()
    }

    pub fn alternate_screen_active(&self) -> bool {
        self.alternate.is_some()
    }

    pub fn foreground_color(&self) -> Option<TerminalColor> {
        self.foreground_color
    }

    pub fn background_color(&self) -> Option<TerminalColor> {
        self.background_color
    }

    pub fn cursor_color(&self) -> Option<TerminalColor> {
        self.cursor_color
    }

    pub fn palette(&self) -> &BTreeMap<u8, TerminalColor> {
        &self.palette
    }

    pub fn event_seq(&self) -> u64 {
        self.event_seq
    }

    pub fn events_since(&self, since: Option<u64>) -> TerminalEventsResponse {
        let since = since.unwrap_or(0);
        let mut dropped = 0;
        if let Some(front) = self.event_log.front()
            && since < front.seq.saturating_sub(1)
        {
            dropped = front.seq - 1 - since;
        }
        let events = self
            .event_log
            .iter()
            .filter(|record| record.seq > since)
            .cloned()
            .collect();
        TerminalEventsResponse {
            events,
            next_seq: self.event_seq,
            dropped,
        }
    }
}

const MOUSE_SHAPE_CURSORS: &[&str] = &[
    "default",
    "context-menu",
    "help",
    "pointer",
    "progress",
    "wait",
    "cell",
    "crosshair",
    "text",
    "vertical-text",
    "alias",
    "copy",
    "move",
    "no-drop",
    "not-allowed",
    "grab",
    "grabbing",
    "all-scroll",
    "col-resize",
    "row-resize",
    "n-resize",
    "e-resize",
    "s-resize",
    "w-resize",
    "ne-resize",
    "nw-resize",
    "se-resize",
    "sw-resize",
    "ew-resize",
    "ns-resize",
    "nesw-resize",
    "nwse-resize",
    "zoom-in",
    "zoom-out",
];

fn default_foreground() -> TerminalColor {
    TerminalColor::Rgb {
        r: 0xd4,
        g: 0xd4,
        b: 0xd4,
    }
}

fn default_background() -> TerminalColor {
    TerminalColor::Rgb {
        r: 0x0c,
        g: 0x0c,
        b: 0x0c,
    }
}

fn default_cursor() -> TerminalColor {
    default_foreground()
}

fn default_xterm_color(index: u8) -> TerminalColor {
    const BASIC: [(u8, u8, u8); 16] = [
        (0x00, 0x00, 0x00),
        (0xcd, 0x00, 0x00),
        (0x00, 0xcd, 0x00),
        (0xcd, 0xcd, 0x00),
        (0x00, 0x00, 0xee),
        (0xcd, 0x00, 0xcd),
        (0x00, 0xcd, 0xcd),
        (0xe5, 0xe5, 0xe5),
        (0x7f, 0x7f, 0x7f),
        (0xff, 0x00, 0x00),
        (0x00, 0xff, 0x00),
        (0xff, 0xff, 0x00),
        (0x5c, 0x5c, 0xff),
        (0xff, 0x00, 0xff),
        (0x00, 0xff, 0xff),
        (0xff, 0xff, 0xff),
    ];
    let (r, g, b) = if index < 16 {
        BASIC[index as usize]
    } else if index < 232 {
        let value = index - 16;
        let component = |part: u8| if part == 0 { 0 } else { 55 + part * 40 };
        (
            component(value / 36),
            component((value % 36) / 6),
            component(value % 6),
        )
    } else {
        let level = 8 + (index - 232) * 10;
        (level, level, level)
    };
    TerminalColor::Rgb { r, g, b }
}

fn color_components(color: TerminalColor) -> (u8, u8, u8) {
    match color {
        TerminalColor::Rgb { r, g, b } => (r, g, b),
        TerminalColor::Indexed { index } => match default_xterm_color(index) {
            TerminalColor::Rgb { r, g, b } => (r, g, b),
            TerminalColor::Indexed { .. } => (0, 0, 0),
        },
    }
}

fn format_osc_color_reply(code: &str, color: TerminalColor) -> String {
    let (r, g, b) = color_components(color);
    let scale = |value: u8| u16::from(value) * 257;
    format!(
        "\x1b]{code};rgb:{:04x}/{:04x}/{:04x}\x1b\\",
        scale(r),
        scale(g),
        scale(b)
    )
}

fn parse_hex_component(part: &str) -> Option<u8> {
    if part.is_empty() || part.len() > 4 || !part.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(part, 16).ok()?;
    let max = (1u32 << (4 * part.len() as u32)) - 1;
    Some(((value * 255 + max / 2) / max) as u8)
}

fn parse_color_spec(spec: &str) -> Option<TerminalColor> {
    let spec = spec.trim();
    if let Some(hex) = spec.strip_prefix('#') {
        return match hex.len() {
            3 => {
                let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
                let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
                let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
                Some(TerminalColor::Rgb { r, g, b })
            }
            6 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                Some(TerminalColor::Rgb { r, g, b })
            }
            12 => {
                let r = parse_hex_component(&hex[0..4])?;
                let g = parse_hex_component(&hex[4..8])?;
                let b = parse_hex_component(&hex[8..12])?;
                Some(TerminalColor::Rgb { r, g, b })
            }
            _ => None,
        };
    }
    let rest = spec
        .strip_prefix("rgb:")
        .or_else(|| spec.strip_prefix("rgba:"))?;
    let mut parts = rest.split('/');
    let r = parse_hex_component(parts.next()?)?;
    let g = parse_hex_component(parts.next()?)?;
    let b = parse_hex_component(parts.next()?)?;
    Some(TerminalColor::Rgb { r, g, b })
}

fn percent_decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let high = (bytes[index + 1] as char).to_digit(16);
            let low = (bytes[index + 2] as char).to_digit(16);
            if let (Some(high), Some(low)) = (high, low) {
                out.push(((high << 4) | low) as u8);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn parse_osc7_cwd(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.len() < 7 || !trimmed[..7].eq_ignore_ascii_case("file://") {
        return None;
    }
    let rest = &trimmed[7..];
    let path_start = rest.find('/')?;
    let mut path = percent_decode(&rest[path_start..]);
    if path.is_empty() {
        return None;
    }
    let bytes = path.as_bytes();
    if bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' {
        path.remove(0);
    }
    Some(path)
}

fn hyperlink_row(row: &[Cell], table: &[HyperlinkDef]) -> TerminalHyperlinkLine {
    let content_len = row
        .iter()
        .rposition(|cell| cell.ch != ' ' || cell.hyperlink.is_some())
        .map_or(0, |index| index + 1);
    let mut runs = Vec::new();
    let mut start = 0;
    while start < content_len {
        let link = row[start].hyperlink;
        let mut end = start + 1;
        while end < content_len && row[end].hyperlink == link {
            end += 1;
        }
        if let Some(index) = link
            && let Some(def) = table.get(index as usize)
        {
            runs.push(TerminalHyperlinkRun {
                start: start.min(u16::MAX as usize) as u16,
                length: (end - start).min(u16::MAX as usize) as u16,
                uri: def.uri.clone(),
                id: def.id.clone(),
            });
        }
        start = end;
    }
    TerminalHyperlinkLine { runs }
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
    fn feed_and_take_replies(&mut self, bytes: &[u8]) -> Vec<u8> {
        self.feed_bytes(bytes);
        self.revision = self.revision.wrapping_add(1);
        self.screen.take_replies()
    }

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
    Input(Vec<u8>),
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
                                let replies = if let Ok(mut shared) = task_shared.lock() {
                                    shared.feed_and_take_replies(&buffer[..count])
                                } else {
                                    Vec::new()
                                };
                                if !replies.is_empty()
                                    && master.write_all(&replies).await.is_err()
                                {
                                    break;
                                }
                            }
                        }
                    }
                    command = rx.recv() => {
                        match command {
                            Some(SessionCommand::Input(data)) => {
                                if !data.is_empty()
                                    && master.write_all(&data).await.is_err()
                                {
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
        let shared = session.shared.lock().expect("terminal state");
        let screen = &shared.screen;
        let (cursor_row, cursor_col, cursor_visible, cursor_style, cursor_blinking) =
            screen.cursor_state();
        let modes = screen.input_modes();
        let hyperlinks = screen.hyperlinks();
        let hyperlinks = if hyperlinks.iter().all(|line| line.runs.is_empty()) {
            Vec::new()
        } else {
            hyperlinks
        };
        let scrollback_hyperlinks = screen.scrollback_hyperlinks();
        let scrollback_hyperlinks = if scrollback_hyperlinks
            .iter()
            .all(|line| line.runs.is_empty())
        {
            Vec::new()
        } else {
            scrollback_hyperlinks
        };
        TerminalSnapshot {
            session_id: session.info.session_id.clone(),
            revision: shared.revision,
            running: shared.running,
            exit_code: shared.exit_code,
            cols: session.info.cols,
            rows: session.info.rows,
            lines: screen.lines(),
            scrollback: screen.scrollback(),
            styled_lines: screen.styled_lines(),
            styled_scrollback: screen.styled_scrollback(),
            cursor_row,
            cursor_col,
            cursor_visible,
            cursor_style,
            cursor_blinking,
            title: screen.title().to_string(),
            cwd: screen.cwd().to_string(),
            bracketed_paste: modes.bracketed_paste,
            focus_reporting: modes.focus_reporting,
            mouse_tracking: modes.mouse_tracking_enabled(),
            mouse_shape: screen.mouse_shape().map(ToOwned::to_owned),
            application_cursor: modes.application_cursor,
            alternate_screen: screen.alternate_screen_active(),
            synchronized_output: modes.synchronized_output,
            win32_input: modes.win32_input,
            hyperlinks,
            scrollback_hyperlinks,
            foreground_color: screen.foreground_color(),
            background_color: screen.background_color(),
            cursor_color: screen.cursor_color(),
            palette: screen.palette().clone(),
            event_seq: screen.event_seq(),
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

    fn send_input(&self, session_id: &str, bytes: Vec<u8>) -> Result<bool, String> {
        let session = self
            .sessions
            .get(session_id)
            .ok_or_else(|| format!("not found: terminal session {session_id}"))?;
        if session.commands.send(SessionCommand::Input(bytes)).is_err() {
            return Err(format!("terminal session {session_id} has ended"));
        }
        Ok(true)
    }

    pub fn input(&self, session_id: &str, data: &str) -> Result<bool, String> {
        self.send_input(session_id, data.as_bytes().to_vec())
    }

    pub fn key(&self, request: &TerminalKeyRequest) -> Result<bool, String> {
        let session = self
            .sessions
            .get(&request.session_id)
            .ok_or_else(|| format!("not found: terminal session {}", request.session_id))?;
        let modes = {
            let shared = session.shared.lock().expect("terminal state");
            shared.screen.input_modes()
        };
        let bytes = encode_terminal_key(request, &modes)?;
        self.send_input(&request.session_id, bytes)
    }

    pub fn paste(&self, request: &TerminalPasteRequest) -> Result<bool, String> {
        let session = self
            .sessions
            .get(&request.session_id)
            .ok_or_else(|| format!("not found: terminal session {}", request.session_id))?;
        let bracketed = {
            let shared = session.shared.lock().expect("terminal state");
            shared.screen.input_modes().bracketed_paste
        };
        let bracketed = bracketed || request.bracketed.unwrap_or(false);
        let bytes = encode_terminal_paste(&request.text, bracketed);
        self.send_input(&request.session_id, bytes)
    }

    pub fn mouse(&self, request: &TerminalMouseRequest) -> Result<bool, String> {
        let session = self
            .sessions
            .get(&request.session_id)
            .ok_or_else(|| format!("not found: terminal session {}", request.session_id))?;
        let modes = {
            let shared = session.shared.lock().expect("terminal state");
            shared.screen.input_modes()
        };
        let bytes = encode_terminal_mouse(request, &modes);
        self.send_input(&request.session_id, bytes)
    }

    pub fn events(
        &self,
        session_id: &str,
        since: Option<u64>,
    ) -> Result<TerminalEventsResponse, String> {
        let session = self
            .sessions
            .get(session_id)
            .ok_or_else(|| format!("not found: terminal session {session_id}"))?;
        let shared = session.shared.lock().expect("terminal state");
        Ok(shared.screen.events_since(since))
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
    fn shared_feed_drains_query_replies_for_pty_writeback() {
        let mut shared = TerminalShared {
            screen: TerminalScreen::new(4, 20),
            running: true,
            exit_code: None,
            revision: 0,
            pending_utf8: Vec::new(),
        };
        let replies = shared.feed_and_take_replies(b"\x1b[c\x1b]11;?\x1b\\");
        assert_eq!(
            replies,
            b"\x1b[?1;2c\x1b]11;rgb:0c0c/0c0c/0c0c\x1b\\".to_vec()
        );
        assert_eq!(shared.revision, 1);
        assert!(shared.feed_and_take_replies(b"ok").is_empty());
        assert_eq!(shared.revision, 2);
    }

    #[test]
    fn parser_suppresses_dcs_apc_sos_pm_until_st_and_never_leaks_payloads() {
        let mut screen = TerminalScreen::new(3, 30);
        screen.feed_str(
            "A\x1bP+q544e\x1b\\B\x1b_Ga=T,f=100;AAAA\x1b\\C\x1b^private\x1b\\D\x1bXsos\x1b\\E",
        );
        assert_eq!(screen.lines()[0], "ABCDE");

        // Control sequences embedded in a DCS/APC payload must not execute or
        // leak; both 7-bit ST (ESC \\) and 8-bit ST (U+009C) terminate.
        screen.feed_str("\r\n\x1bP\x1b[31mLEAK\x1b\\X\x1b_ignored\u{009c}Y\x1bPz\u{009c}Z");
        assert_eq!(screen.lines()[1], "XYZ");
        assert!(screen.styled_lines()[1].runs.is_empty());

        // A normal OSC title after the ignored strings still parses.
        screen.feed_str("\x1b]2;after\x1b\\");
        assert_eq!(screen.title(), "after");
        assert!(screen.take_replies().is_empty());
    }

    #[test]
    fn parses_terminal_modes_origin_autowrap_insert_and_reset() {
        let mut screen = TerminalScreen::new(4, 10);
        screen.feed_str(
            "\x1b[?1h\x1b[?4h\x1b[?6h\x1b[?7l\x1b[?2004h\x1b[?1004h\x1b[?1002h\x1b[?1015h\x1b[?2026h\x1b[?9001h",
        );
        let modes = screen.input_modes();
        assert!(modes.application_cursor);
        assert!(modes.insert);
        assert!(modes.origin);
        assert!(!modes.auto_wrap);
        assert!(modes.bracketed_paste);
        assert!(modes.focus_reporting);
        assert_eq!(modes.mouse_tracking, MouseTrackingMode::Button);
        assert_eq!(modes.mouse_encoding, MouseEncoding::Urxvt);
        assert!(modes.synchronized_output);
        assert!(modes.win32_input);
        assert!(modes.mouse_tracking_enabled());

        screen.feed_str("\x1b[?1002l\x1b[?1015l");
        let modes = screen.input_modes();
        assert_eq!(modes.mouse_tracking, MouseTrackingMode::None);
        assert_eq!(modes.mouse_encoding, MouseEncoding::Default);
        assert!(!modes.mouse_tracking_enabled());

        // Origin mode confines CUP and cursor movement to the scroll region.
        let mut origin = TerminalScreen::new(4, 10);
        origin.feed_str("\x1b[2;3r\x1b[?6h");
        assert_eq!(origin.cursor(), (1, 0));
        origin.feed_str("\x1b[1;1H");
        assert_eq!(origin.cursor(), (1, 0));
        origin.feed_str("\x1b[9;1H");
        assert_eq!(origin.cursor(), (2, 0));
        origin.feed_str("\x1b[?6l");
        assert_eq!(origin.cursor(), (0, 0));

        // DECAWM off overwrites the right margin instead of wrapping.
        let mut nowrap = TerminalScreen::new(2, 4);
        nowrap.feed_str("\x1b[?7lABCDE");
        assert_eq!(nowrap.lines()[0], "ABCE");
        assert_eq!(nowrap.cursor(), (0, 3));

        // IRM shifts existing cells to the right.
        let mut insert = TerminalScreen::new(1, 8);
        insert.feed_str("abc\x1b[?4h\x1b[1;1HZ");
        assert_eq!(insert.lines()[0], "Zabc");
        insert.feed_str("Q");
        assert_eq!(insert.lines()[0], "ZQabc");
        insert.feed_str("\x1b[?4l\x1b[1;1H!");
        assert_eq!(insert.lines()[0], "!Qabc");

        // RIS resets input modes.
        screen.feed_str("\x1bc");
        let modes = screen.input_modes();
        assert!(!modes.bracketed_paste);
        assert!(modes.auto_wrap);
        assert_eq!(modes.mouse_tracking, MouseTrackingMode::None);
    }

    #[test]
    fn replies_to_device_attributes_status_reports_and_color_queries() {
        let mut screen = TerminalScreen::new(4, 20);
        screen.feed_str("\x1b[c");
        assert_eq!(screen.take_replies(), b"\x1b[?1;2c".to_vec());
        assert!(screen.take_replies().is_empty());

        screen.feed_str("\x1b[>c");
        assert_eq!(screen.take_replies(), b"\x1b[>0;10;1c".to_vec());

        screen.feed_str("ab\x1b[5n\x1b[6n\x1b[?6n");
        assert_eq!(
            screen.take_replies(),
            b"\x1b[0n\x1b[1;3R\x1b[?1;3R".to_vec()
        );

        screen.feed_str("\x1b[?2004h\x1b[?2004$p\x1b[?99$p\x1b[4h\x1b[4$p");
        assert_eq!(
            screen.take_replies(),
            b"\x1b[?2004;1$y\x1b[?99;0$y\x1b[4;1$y".to_vec()
        );
        screen.feed_str("\x1b[?2004l\x1b[?2004$p");
        assert_eq!(screen.take_replies(), b"\x1b[?2004;2$y".to_vec());

        screen.feed_str("\x1b]11;?\x1b\\");
        assert_eq!(
            screen.take_replies(),
            b"\x1b]11;rgb:0c0c/0c0c/0c0c\x1b\\".to_vec()
        );
        screen.feed_str("\x1b]11;#112233\x1b\\\x1b]11;?\x1b\\");
        assert_eq!(
            screen.take_replies(),
            b"\x1b]11;rgb:1111/2222/3333\x1b\\".to_vec()
        );
        screen.feed_str("\x1b]4;1;?\x1b\\\x1b]4;2;#abcdef\x1b\\\x1b]4;2;?\x1b\\");
        assert_eq!(
            screen.take_replies(),
            b"\x1b]4;1;rgb:cdcd/0000/0000\x1b\\\x1b]4;2;rgb:abab/cdcd/efef\x1b\\".to_vec()
        );

        screen.feed_str("\x1b[?u\x1b[>5u\x1b[?u");
        assert_eq!(screen.take_replies(), b"\x1b[?0u\x1b[?5u".to_vec());
    }

    #[test]
    fn parses_osc_metadata_events_hyperlinks_colors_and_clipboard() {
        let mut screen = TerminalScreen::new(3, 40);
        screen.feed_str("\x1b]2;Title\x1b\\");
        screen.feed_str("\x1b]0;Title2\x07");
        screen.feed_str("\x1b]7;file://host/home/a%20b\x1b\\");
        screen.feed_str("\x1b]9;9;C:\\work\x07");
        screen.feed_str("\x07");
        screen.feed_str("\x1b]8;id=abc;https://example.com\x1b\\link\x1b]8;;\x1b\\tail");
        screen.feed_str("\x1b]22;pointer\x1b\\");
        screen.feed_str("\x1b]4;1;#010203\x1b\\");
        screen.feed_str("\x1b]10;#111213\x1b\\");
        screen.feed_str("\x1b]11;rgb:2020/3030/4040\x1b\\");
        screen.feed_str("\x1b]52;c;aGVsbG8=\x1b\\");

        assert_eq!(screen.title(), "Title2");
        assert_eq!(screen.cwd(), "C:\\work");
        assert_eq!(screen.mouse_shape(), Some("pointer"));
        assert_eq!(screen.lines()[0], "linktail");

        let links = screen.hyperlinks();
        assert_eq!(links[0].runs.len(), 1);
        assert_eq!((links[0].runs[0].start, links[0].runs[0].length), (0, 4));
        assert_eq!(links[0].runs[0].uri, "https://example.com");
        assert_eq!(links[0].runs[0].id.as_deref(), Some("abc"));

        assert_eq!(
            screen.palette().get(&1),
            Some(&TerminalColor::Rgb { r: 1, g: 2, b: 3 })
        );
        assert_eq!(
            screen.foreground_color(),
            Some(TerminalColor::Rgb {
                r: 0x11,
                g: 0x12,
                b: 0x13
            })
        );
        assert_eq!(
            screen.background_color(),
            Some(TerminalColor::Rgb {
                r: 0x20,
                g: 0x30,
                b: 0x40
            })
        );

        let events = screen.events_since(Some(0));
        let kinds: Vec<&str> = events
            .events
            .iter()
            .map(|record| match &record.event {
                TerminalEvent::Bell => "bell",
                TerminalEvent::Title { .. } => "title",
                TerminalEvent::Cwd { .. } => "cwd",
                TerminalEvent::Clipboard { .. } => "clipboard",
            })
            .collect();
        assert_eq!(
            kinds,
            vec!["title", "title", "cwd", "cwd", "bell", "clipboard"]
        );
        assert_eq!(events.next_seq, 6);
        assert_eq!(screen.event_seq(), 6);
        let last = events.events.last().unwrap();
        assert_eq!(
            last.event,
            TerminalEvent::Clipboard {
                selection: "c".into(),
                text: "aGVsbG8=".into()
            }
        );

        let later = screen.events_since(Some(4));
        assert_eq!(later.events.len(), 2);
        assert_eq!((later.events[0].seq, later.events[1].seq), (5, 6));
        assert_eq!(later.next_seq, 6);
        assert_eq!(later.dropped, 0);
        assert!(screen.take_replies().is_empty());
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
