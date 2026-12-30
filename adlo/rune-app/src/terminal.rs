//! `/pty` WebSocket terminal client and binary render-frame decoder.
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]

use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TerminalOptions {
    pub shell: Option<String>,
    pub cwd: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TerminalCell {
    pub text: String,
    pub fg: (u8, u8, u8),
    pub bg: (u8, u8, u8),
    pub flags: u16,
    pub underline: Option<(u8, u8, u8)>,
    pub selected: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TerminalCursor {
    pub x: u16,
    pub y: i32,
    pub visible: bool,
    pub wide_tail: bool,
    pub blinking: bool,
    pub password: bool,
    pub style: u8,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TerminalImagePlacement {
    pub image_id: u32,
    pub viewport_col: i32,
    pub viewport_row: i32,
    pub grid_cols: u32,
    pub grid_rows: u32,
    pub pixel_width: u32,
    pub pixel_height: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TerminalImage {
    pub image_id: u32,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TerminalState {
    pub connected: bool,
    pub status: String,
    pub session_id: Option<String>,
    pub cwd: Option<String>,
    pub title: Option<String>,
    pub cols: u16,
    pub rows: u16,
    pub lines: Vec<String>,
    /// Full-color cell grid keyed by row y (synced from render frames).
    pub cell_lines: BTreeMap<i32, Vec<TerminalCell>>,
    /// Row selection ranges keyed by row y (inclusive start, exclusive end).
    pub row_selection: BTreeMap<i32, (u16, u16)>,
    pub cursor: TerminalCursor,
    pub cursor_color: (u8, u8, u8),
    pub default_bg: (u8, u8, u8),
    pub default_fg: (u8, u8, u8),
    pub image_placements: Vec<TerminalImagePlacement>,
    pub images: BTreeMap<u32, TerminalImage>,
    pub error: Option<String>,
    pub frame_count: u64,
    pub generation: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedFrame {
    pub full: bool,
    pub cols: u16,
    pub rows: u16,
    pub background: (u8, u8, u8),
    pub foreground: (u8, u8, u8),
    pub cursor_color: (u8, u8, u8),
    pub cursor: TerminalCursor,
    pub rows_data: Vec<(i32, String)>,
    pub row_cells: Vec<(i32, Vec<TerminalCell>)>,
    pub row_selections: Vec<(i32, Option<(u16, u16)>)>,
    pub image_placements: Vec<TerminalImagePlacement>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedImage {
    pub image_id: u32,
    pub generation: u64,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end =
            self.pos.checked_add(n).ok_or_else(|| "terminal frame length overflow".to_string())?;
        let slice =
            self.bytes.get(self.pos..end).ok_or_else(|| "terminal frame truncated".to_string())?;
        self.pos = end;
        Ok(slice)
    }

    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, String> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn i32(&mut self) -> Result<i32, String> {
        let b = self.take(4)?;
        Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn u32(&mut self) -> Result<u32, String> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn u64(&mut self) -> Result<u64, String> {
        let b = self.take(8)?;
        Ok(u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]))
    }

    fn rgb_value(&mut self) -> Result<(u8, u8, u8), String> {
        let bytes = self.take(3)?;
        Ok((bytes[0], bytes[1], bytes[2]))
    }

    fn text(&mut self) -> Result<String, String> {
        let len = self.u16()? as usize;
        let bytes = self.take(len)?;
        String::from_utf8(bytes.to_vec()).map_err(|e| format!("terminal frame utf8: {e}"))
    }
}

/// Decode a `WIRE_RENDER_FRAME` binary frame into the cell grid (text plus
/// foreground/background/underline/selection flags), cursor state, and image
/// placements.
pub fn decode_render_frame(bytes: &[u8]) -> Result<DecodedFrame, String> {
    let mut r = Reader::new(bytes);
    let message_type = r.u8()?;
    if message_type != 1 {
        return Err(format!("unsupported terminal frame type {message_type}"));
    }
    let _session_id = r.text()?;
    let flags = r.u8()?;
    let full = flags & 1 != 0;
    let cols = r.u16()?;
    let rows = r.u16()?;
    let _dirty = r.u8()?;
    let cursor_x = r.u16()?;
    let cursor_y = r.i32()?;
    let cursor_flags = r.u8()?;
    let cursor_style = r.u8()?;
    let cursor = TerminalCursor {
        x: cursor_x,
        y: cursor_y,
        visible: cursor_flags & 4 != 0,
        wide_tail: cursor_flags & 2 != 0,
        blinking: cursor_flags & 8 != 0,
        password: cursor_flags & 16 != 0,
        style: cursor_style,
    };
    let background = r.rgb_value()?;
    let foreground = r.rgb_value()?;
    let cursor_color = r.rgb_value()?;
    let _cursor_has_value = r.u8()?;
    if full {
        r.take(256 * 3)?;
    }
    let row_count = r.u16()?;
    let mut rows_data = Vec::with_capacity(row_count as usize);
    let mut row_cells = Vec::with_capacity(row_count as usize);
    let mut row_selections = Vec::with_capacity(row_count as usize);
    for _ in 0..row_count {
        let y = r.i32()?;
        let row_flags = r.u8()?;
        let sel_start = r.u16()?;
        let sel_end = r.u16()?;
        let selection = if row_flags & 2 != 0 { Some((sel_start, sel_end)) } else { None };
        let cell_count = r.u16()?;
        let mut line = String::new();
        let mut cells = Vec::with_capacity(cell_count as usize);
        for _ in 0..cell_count {
            let text = r.text()?;
            let flags = r.u16()?;
            let fg = r.rgb_value()?;
            let bg = r.rgb_value()?;
            let underline_present = r.u8()?;
            let underline = if underline_present != 0 { Some(r.rgb_value()?) } else { None };
            let selected = r.u8()? != 0;
            line.push_str(&text);
            cells.push(TerminalCell { text, fg, bg, flags, underline, selected });
        }
        rows_data.push((y, line));
        row_cells.push((y, cells));
        row_selections.push((y, selection));
    }
    let image_count = r.u16()?;
    let mut image_placements = Vec::with_capacity(image_count as usize);
    for _ in 0..image_count {
        let _protocol = r.u32()?;
        let image_id = r.u32()?;
        let _generation = r.u64()?;
        let _layer = r.u32()?;
        let _z = r.i32()?;
        let viewport_col = r.i32()?;
        let viewport_row = r.i32()?;
        let grid_cols = r.u32()?;
        let grid_rows = r.u32()?;
        let _cell_offset_x = r.u32()?;
        let _cell_offset_y = r.u32()?;
        let pixel_width = r.u32()?;
        let pixel_height = r.u32()?;
        let _source_x = r.u32()?;
        let _source_y = r.u32()?;
        let _source_width = r.u32()?;
        let _source_height = r.u32()?;
        let _kitty_placement_id = r.u32()?;
        let _kitty_kind = r.u32()?;
        image_placements.push(TerminalImagePlacement {
            image_id,
            viewport_col,
            viewport_row,
            grid_cols,
            grid_rows,
            pixel_width,
            pixel_height,
        });
    }
    let _placements_generation = r.u64()?;
    Ok(DecodedFrame {
        full,
        cols,
        rows,
        background,
        foreground,
        cursor_color,
        cursor,
        rows_data,
        row_cells,
        row_selections,
        image_placements,
    })
}

/// Decode a `WIRE_IMAGE_FRAME` binary frame into RGBA pixels.
pub fn decode_image_frame(bytes: &[u8]) -> Result<DecodedImage, String> {
    let mut r = Reader::new(bytes);
    let message_type = r.u8()?;
    if message_type != 2 {
        return Err(format!("unsupported image frame type {message_type}"));
    }
    let _session_id = r.text()?;
    let image_id = r.u32()?;
    let generation = r.u64()?;
    let width = r.u32()?;
    let height = r.u32()?;
    let format = r.u8()?;
    let pixel_bytes_len = r.u32()? as usize;
    let pixels = r.take(pixel_bytes_len)?;
    let px_count = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| "terminal image dimensions overflow".to_string())?;
    let rgba = match format {
        0 => {
            if pixels.len() != px_count * 3 {
                return Err("terminal image RGB length mismatch".to_string());
            }
            let mut out = Vec::with_capacity(px_count * 4);
            for rgb in pixels.chunks_exact(3) {
                out.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
            }
            out
        },
        1 => {
            if pixels.len() != px_count * 4 {
                return Err("terminal image RGBA length mismatch".to_string());
            }
            pixels.to_vec()
        },
        3 => {
            if pixels.len() != px_count * 2 {
                return Err("terminal image GrayAlpha length mismatch".to_string());
            }
            let mut out = Vec::with_capacity(px_count * 4);
            for ga in pixels.chunks_exact(2) {
                out.extend_from_slice(&[ga[0], ga[0], ga[0], ga[1]]);
            }
            out
        },
        4 => {
            if pixels.len() != px_count {
                return Err("terminal image Gray length mismatch".to_string());
            }
            let mut out = Vec::with_capacity(px_count * 4);
            for gray in pixels {
                let g = *gray;
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        },
        other => return Err(format!("unsupported terminal image format {other}")),
    };
    Ok(DecodedImage { image_id, generation, width, height, rgba })
}

pub fn apply_image_frame(state: &mut TerminalState, image: DecodedImage) {
    state.images.insert(
        image.image_id,
        TerminalImage {
            image_id: image.image_id,
            width: image.width,
            height: image.height,
            rgba: image.rgba,
        },
    );
    state.generation = state.generation.saturating_add(1);
}

pub fn apply_render_frame(
    state: &mut TerminalState,
    rows: &mut BTreeMap<i32, String>,
    frame: DecodedFrame,
) {
    if frame.full || state.cols != frame.cols || state.rows != frame.rows {
        rows.clear();
        state.cell_lines.clear();
        state.row_selection.clear();
        state.cols = frame.cols;
        state.rows = frame.rows;
        state.default_bg = frame.background;
        state.default_fg = frame.foreground;
    }
    state.cursor = frame.cursor;
    state.cursor_color = frame.cursor_color;
    state.image_placements = frame.image_placements;
    for (y, line) in frame.rows_data {
        rows.insert(y, line);
    }
    for (y, cells) in frame.row_cells {
        state.cell_lines.insert(y, cells);
    }
    for (y, selection) in frame.row_selections {
        if let Some(range) = selection {
            state.row_selection.insert(y, range);
        } else {
            state.row_selection.remove(&y);
        }
    }
    state.lines = rows.values().cloned().collect();
    state.frame_count = state.frame_count.saturating_add(1);
    state.generation = state.generation.saturating_add(1);
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerText {
    pub kind: String,
    pub session_id: Option<String>,
    pub message: Option<String>,
    pub cwd: Option<String>,
    pub title: Option<String>,
    pub cols: Option<u16>,
    pub rows: Option<u16>,
}

pub fn parse_server_text(text: &str) -> ServerText {
    let value: serde_json::Value = serde_json::from_str(text).unwrap_or(serde_json::Value::Null);
    ServerText {
        kind: value.get("kind").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        session_id: value.get("sessionId").and_then(|v| v.as_str()).map(str::to_string),
        message: value.get("message").and_then(|v| v.as_str()).map(str::to_string),
        cwd: value.get("cwd").and_then(|v| v.as_str()).map(str::to_string),
        title: value.get("title").and_then(|v| v.as_str()).map(str::to_string),
        cols: value.get("cols").and_then(|v| v.as_u64()).and_then(|v| u16::try_from(v).ok()),
        rows: value.get("rows").and_then(|v| v.as_u64()).and_then(|v| u16::try_from(v).ok()),
    }
}

pub fn to_ws_url(base_url: &str) -> String {
    let base = base_url.trim_end_matches('/');
    let ws = if let Some(rest) = base.strip_prefix("https://") {
        format!("wss://{rest}")
    } else if let Some(rest) = base.strip_prefix("http://") {
        format!("ws://{rest}")
    } else {
        base.to_string()
    };
    format!("{ws}/pty")
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::sync::{Arc, Mutex};

    use futures::{SinkExt, StreamExt};
    use rune::Waker;
    use tokio_tungstenite::tungstenite::Message;

    use super::*;

    enum Cmd {
        Input(String),
        Resize { cols: u16, rows: u16 },
        Reconnect,
    }

    pub struct TerminalClient {
        state: Arc<Mutex<TerminalState>>,
        tx: tokio::sync::mpsc::UnboundedSender<Cmd>,
    }

    impl TerminalClient {
        pub fn start_with_options(base_url: &str, waker: Waker, options: TerminalOptions) -> Self {
            let state = Arc::new(Mutex::new(TerminalState {
                status: "连接中…".to_string(),
                cols: 80,
                rows: 24,
                cwd: options.cwd.clone(),
                ..TerminalState::default()
            }));
            let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
            let base = base_url.to_string();
            let shared = Arc::clone(&state);
            std::thread::spawn(move || {
                let rt = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
                    Ok(rt) => rt,
                    Err(error) => {
                        set_error(&shared, &format!("tokio runtime: {error}"), &waker);
                        return;
                    },
                };
                rt.block_on(run_worker(base, shared, rx, waker, options));
            });
            Self { state, tx }
        }

        pub fn state(&self) -> Arc<Mutex<TerminalState>> {
            Arc::clone(&self.state)
        }

        pub fn send_input(&self, data: String) {
            let _ = self.tx.send(Cmd::Input(data));
        }

        pub fn resize(&self, cols: u16, rows: u16) {
            let _ = self.tx.send(Cmd::Resize { cols, rows });
        }

        pub fn reconnect(&self) {
            let _ = self.tx.send(Cmd::Reconnect);
        }
    }

    fn wake(waker: &Waker) {
        waker();
    }

    fn set_error(shared: &Arc<Mutex<TerminalState>>, message: &str, waker: &Waker) {
        if let Ok(mut state) = shared.lock() {
            state.connected = false;
            state.error = Some(message.to_string());
            state.status = format!("已断开：{message}");
            state.generation = state.generation.saturating_add(1);
        }
        wake(waker);
    }

    async fn send_json(
        socket: &mut tokio_tungstenite::WebSocketStream<
            tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
        >,
        value: serde_json::Value,
    ) -> Result<(), String> {
        socket.send(Message::Text(value.to_string())).await.map_err(|e| format!("send failed: {e}"))
    }

    async fn run_worker(
        base_url: String,
        shared: Arc<Mutex<TerminalState>>,
        mut rx: tokio::sync::mpsc::UnboundedReceiver<Cmd>,
        waker: Waker,
        options: TerminalOptions,
    ) {
        let ws_url = to_ws_url(&base_url);
        loop {
            if let Ok(mut state) = shared.lock() {
                state.status = "连接中…".to_string();
                state.error = None;
                state.generation = state.generation.saturating_add(1);
            }
            wake(&waker);
            let connect = tokio_tungstenite::connect_async(&ws_url).await;
            let (mut socket, _) = match connect {
                Ok(pair) => pair,
                Err(error) => {
                    set_error(&shared, &format!("连接失败：{error}"), &waker);
                    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                    continue;
                },
            };
            let mut session_id: Option<String> = None;
            let mut rows: BTreeMap<i32, String> = BTreeMap::new();
            let mut pending_inputs: Vec<String> = Vec::new();
            let initial_dims =
                shared.lock().map(|s| (s.cols.max(20), s.rows.max(5))).unwrap_or((80, 24));
            let mut create = serde_json::json!({
                "kind": "create",
                "cols": initial_dims.0,
                "rows": initial_dims.1,
            });
            if let Some(shell) = &options.shell {
                create["shell"] = serde_json::Value::String(shell.clone());
            }
            if let Some(cwd) = &options.cwd {
                create["cwd"] = serde_json::Value::String(cwd.clone());
            }
            if let Err(error) = send_json(&mut socket, create).await {
                set_error(&shared, &error, &waker);
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                continue;
            }
            let reason = loop {
                tokio::select! {
                    incoming = socket.next() => {
                        match incoming {
                            Some(Ok(Message::Text(text))) => {
                                let parsed = parse_server_text(&text);
                                match parsed.kind.as_str() {
                                    "created" => {
                                        session_id = parsed.session_id.clone();
                                        if let Ok(mut state) = shared.lock() {
                                            state.connected = true;
                                            state.session_id = session_id.clone();
                                            state.status = "已连接".to_string();
                                            state.error = None;
                                            if let Some(cols) = parsed.cols { state.cols = cols; }
                                            if let Some(rows_n) = parsed.rows { state.rows = rows_n; }
                                            if let Some(cwd) = parsed.cwd.clone() { state.cwd = Some(cwd); }
                                            state.generation = state.generation.saturating_add(1);
                                        }
                                        wake(&waker);
                                        for data in pending_inputs.drain(..) {
                                            if let Some(sid) = &session_id {
                                                let _ = send_json(&mut socket, serde_json::json!({
                                                    "kind": "input",
                                                    "sessionId": sid,
                                                    "data": data,
                                                })).await;
                                            }
                                        }
                                    }
                                    "error" => {
                                        let message = parsed.message.unwrap_or_else(|| "terminal error".to_string());
                                        if let Ok(mut state) = shared.lock() {
                                            state.error = Some(message.clone());
                                            state.status = format!("错误：{message}");
                                            state.generation = state.generation.saturating_add(1);
                                        }
                                        wake(&waker);
                                    }
                                    "terminated" => {
                                        if let Ok(mut state) = shared.lock() {
                                            state.connected = false;
                                            state.status = "会话已结束".to_string();
                                            state.generation = state.generation.saturating_add(1);
                                        }
                                        wake(&waker);
                                        break "会话已结束".to_string();
                                    }
                                    "title" => {
                                        if let Some(title) = parsed.title {
                                            if let Ok(mut state) = shared.lock() {
                                                state.title = Some(title);
                                                state.generation = state.generation.saturating_add(1);
                                            }
                                            wake(&waker);
                                        }
                                    }
                                    "pwd" => {
                                        if let Some(cwd) = parsed.cwd {
                                            if let Ok(mut state) = shared.lock() {
                                                state.cwd = Some(cwd);
                                                state.generation = state.generation.saturating_add(1);
                                            }
                                            wake(&waker);
                                        }
                                    }
                                    "bell" | "pong" => {}
                                    _ => {}
                                }
                            }
                            Some(Ok(Message::Binary(bytes))) => {
                                if let Ok(frame) = decode_render_frame(&bytes) {
                                    if let Ok(mut state) = shared.lock() {
                                        apply_render_frame(&mut state, &mut rows, frame);
                                    }
                                    wake(&waker);
                                } else if let Ok(image) = decode_image_frame(&bytes) {
                                    if let Ok(mut state) = shared.lock() {
                                        apply_image_frame(&mut state, image);
                                    }
                                    wake(&waker);
                                }
                            }
                            Some(Ok(Message::Close(_))) | None => break "连接已关闭".to_string(),
                            Some(Err(error)) => break format!("连接错误：{error}"),
                            Some(Ok(_)) => {}
                        }
                    }
                    cmd = rx.recv() => {
                        match cmd {
                            Some(Cmd::Input(data)) => {
                                if let Some(sid) = &session_id {
                                    if let Err(error) = send_json(&mut socket, serde_json::json!({
                                        "kind": "input",
                                        "sessionId": sid,
                                        "data": data,
                                    })).await {
                                        break error;
                                    }
                                } else {
                                    pending_inputs.push(data);
                                }
                            }
                            Some(Cmd::Resize { cols, rows: next_rows }) => {
                                if let Ok(mut state) = shared.lock() {
                                    state.cols = cols;
                                    state.rows = next_rows;
                                    state.generation = state.generation.saturating_add(1);
                                }
                                wake(&waker);
                                if let Some(sid) = &session_id {
                                    let _ = send_json(&mut socket, serde_json::json!({
                                        "kind": "resize",
                                        "sessionId": sid,
                                        "cols": cols,
                                        "rows": next_rows,
                                        "cellWidth": 8,
                                        "cellHeight": 16,
                                    })).await;
                                }
                            }
                            Some(Cmd::Reconnect) => break "手动重连".to_string(),
                            None => return,
                        }
                    }
                }
            };
            if let Ok(mut state) = shared.lock() {
                state.connected = false;
                state.status = format!("{reason}，重连中…");
                state.generation = state.generation.saturating_add(1);
            }
            wake(&waker);
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::TerminalClient;

#[cfg(target_arch = "wasm32")]
pub struct TerminalClient {
    state: std::sync::Arc<std::sync::Mutex<TerminalState>>,
}

#[cfg(target_arch = "wasm32")]
impl TerminalClient {
    pub fn start_with_options(
        _base_url: &str,
        _waker: rune::Waker,
        _options: TerminalOptions,
    ) -> Self {
        Self {
            state: std::sync::Arc::new(std::sync::Mutex::new(TerminalState {
                status: "Web 端终端待接入".to_string(),
                ..TerminalState::default()
            })),
        }
    }

    pub fn state(&self) -> std::sync::Arc<std::sync::Mutex<TerminalState>> {
        std::sync::Arc::clone(&self.state)
    }

    pub fn send_input(&self, _data: String) {}
    pub fn resize(&self, _cols: u16, _rows: u16) {}
    pub fn reconnect(&self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn push_u16(out: &mut Vec<u8>, v: u16) {
        out.extend_from_slice(&v.to_le_bytes());
    }

    fn push_i32(out: &mut Vec<u8>, v: i32) {
        out.extend_from_slice(&v.to_le_bytes());
    }

    fn push_text(out: &mut Vec<u8>, text: &str) {
        push_u16(out, text.len() as u16);
        out.extend_from_slice(text.as_bytes());
    }

    fn render_frame(full: bool, cols: u16, rows: u16, rows_data: &[(i32, &[&str])]) -> Vec<u8> {
        let mut out = Vec::new();
        out.push(1);
        push_text(&mut out, "s1");
        out.push(u8::from(full));
        push_u16(&mut out, cols);
        push_u16(&mut out, rows);
        out.push(2);
        push_u16(&mut out, 0);
        push_i32(&mut out, 1);
        out.push(4);
        out.push(1);
        out.extend_from_slice(&[0, 0, 0, 255, 255, 255, 7, 8, 9, 1]);
        if full {
            out.resize(out.len() + 256 * 3, 0);
        }
        push_u16(&mut out, rows_data.len() as u16);
        for (y, cells) in rows_data {
            push_i32(&mut out, *y);
            out.push(if *y == 1 { 2 } else { 0 });
            push_u16(&mut out, 0);
            push_u16(&mut out, if *y == 1 { 2 } else { 0 });
            push_u16(&mut out, cells.len() as u16);
            for cell in *cells {
                push_text(&mut out, cell);
                push_u16(&mut out, 0);
                out.extend_from_slice(&[1, 2, 3, 4, 5, 6]);
                out.push(0);
                out.push(0);
            }
        }
        push_u16(&mut out, 0);
        out.extend_from_slice(&0u64.to_le_bytes());
        out
    }

    #[test]
    fn decode_full_frame_reads_cells() {
        let bytes = render_frame(true, 2, 2, &[(0, &["h", "i"]), (1, &["o", "k"])]);
        let frame = decode_render_frame(&bytes).unwrap();
        assert!(frame.full);
        assert_eq!(frame.cols, 2);
        assert_eq!(frame.rows, 2);
        assert_eq!(frame.rows_data, vec![(0, "hi".to_string()), (1, "ok".to_string())]);
        assert_eq!(frame.row_cells.len(), 2);
        let (_, first_row) = &frame.row_cells[0];
        assert_eq!(first_row.len(), 2);
        assert_eq!(first_row[0].text, "h");
        assert_eq!(first_row[0].fg, (1, 2, 3));
        assert_eq!(first_row[0].bg, (4, 5, 6));
        assert!(frame.cursor.visible);
        assert_eq!((frame.cursor.x, frame.cursor.y), (0, 1));
        assert_eq!(frame.cursor.style, 1);
        assert_eq!(frame.cursor_color, (7, 8, 9));
        assert_eq!(frame.row_selections[0], (0, None));
        assert_eq!(frame.row_selections[1], (1, Some((0, 2))));
    }

    #[test]
    fn apply_render_frame_merges_partial_rows() {
        let mut state = TerminalState::default();
        let mut rows = BTreeMap::new();
        let full = decode_render_frame(&render_frame(
            true,
            10,
            2,
            &[(0, &["$", " ", "e"]), (1, &["$", " ", "h"])],
        ))
        .unwrap();
        apply_render_frame(&mut state, &mut rows, full);
        assert_eq!(state.lines, vec!["$ e".to_string(), "$ h".to_string()]);
        assert_eq!(state.cell_lines.len(), 2);
        assert_eq!(state.cell_lines[&0][0].text, "$");
        assert_eq!(state.cell_lines[&0][0].fg, (1, 2, 3));
        assert_eq!(state.cursor.y, 1);
        assert_eq!(state.cursor_color, (7, 8, 9));
        assert_eq!(state.row_selection.get(&1), Some(&(0, 2)));
        assert!(!state.row_selection.contains_key(&0));
        let partial =
            decode_render_frame(&render_frame(false, 10, 2, &[(1, &["$", " ", "x"])])).unwrap();
        apply_render_frame(&mut state, &mut rows, partial);
        assert_eq!(state.lines, vec!["$ e".to_string(), "$ x".to_string()]);
        assert_eq!(state.frame_count, 2);
    }

    #[test]
    fn image_frame_decodes_rgb_and_converts_to_rgba() {
        let mut bytes = Vec::new();
        bytes.push(2);
        push_text(&mut bytes, "s1");
        bytes.extend_from_slice(&7u32.to_le_bytes());
        bytes.extend_from_slice(&3u64.to_le_bytes());
        bytes.extend_from_slice(&2u32.to_le_bytes());
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.push(0);
        bytes.extend_from_slice(&6u32.to_le_bytes());
        bytes.extend_from_slice(&[10, 20, 30, 40, 50, 60]);
        let decoded = decode_image_frame(&bytes).unwrap();
        assert_eq!(decoded.image_id, 7);
        assert_eq!((decoded.width, decoded.height), (2, 1));
        assert_eq!(decoded.rgba, vec![10, 20, 30, 255, 40, 50, 60, 255]);
        let mut state = TerminalState::default();
        apply_image_frame(&mut state, decoded);
        assert_eq!(state.images.len(), 1);
        assert_eq!(state.images[&7].width, 2);
        assert_eq!(state.generation, 1);
        assert!(decode_image_frame(&[1, 2, 3]).is_err());
    }

    #[test]
    fn parse_server_text_reads_created_and_error() {
        let created = parse_server_text(
            r#"{"kind":"created","sessionId":"term-1","cols":120,"rows":30,"cwd":"/repo"}"#,
        );
        assert_eq!(created.kind, "created");
        assert_eq!(created.session_id.as_deref(), Some("term-1"));
        assert_eq!(created.cols, Some(120));
        assert_eq!(created.rows, Some(30));
        assert_eq!(created.cwd.as_deref(), Some("/repo"));
        let pwd = parse_server_text(r#"{"kind":"pwd","cwd":"/next"}"#);
        assert_eq!(pwd.cwd.as_deref(), Some("/next"));
        let error = parse_server_text(r#"{"kind":"error","message":"boom"}"#);
        assert_eq!(error.kind, "error");
        assert_eq!(error.message.as_deref(), Some("boom"));
    }

    #[test]
    fn ws_url_maps_http_and_https() {
        assert_eq!(to_ws_url("http://127.0.0.1:3080"), "ws://127.0.0.1:3080/pty");
        assert_eq!(to_ws_url("https://adlo.example/"), "wss://adlo.example/pty");
    }
}
