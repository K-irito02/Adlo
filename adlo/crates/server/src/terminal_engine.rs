//! 后端终端引擎会话：每个 PTY 会话由一个独立线程独占 libghostty-vt 状态。
//!
//! 协议分两类：
//! - JSON 文本帧承载控制消息（created / terminated / error / effects / search 回执）。
//! - 二进制帧承载渲染状态（`WIRE_RENDER_FRAME`，首帧全量，后续脏行差分）。
//!
//! 引擎线程独占 `Terminal` / `RenderState` / `KeyEncoder` / `MouseEncoder`（这些对象
//! 不跨线程共享）；PTY 读取任务把原始输出字节送入有界命令队列形成背压；出站帧经
//! 有界 WebSocket 发送队列阻塞投递，慢客户端会反向暂停引擎与 PTY 读取。

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use adl_errors::AppError;
use adl_ghostty_vt::{
    Colors, CursorStyle, Dirty, Effect, Frame, KeyAction, KeyEncoder, KeyEvent, MouseAction,
    MouseButton, MouseEncoder, MouseEvent, MouseGeometry, RenderState, Rgb, SearchStatus, Terminal,
    Win32Key, encode_focus, encode_paste, keys, mods,
};
use adl_pty::{AsyncSessionManager, PtyEventEmitter};
use serde_json::{Value, json};
use tokio::sync::mpsc;

/// 引擎命令队列容量：满时 PTY 读取任务等待，形成由 WS 出站队列传导回来的背压。
const ENGINE_COMMAND_CAPACITY: usize = 512;
/// 单次读取 PTY 合批的最大字节数由 `adl-pty` 的 OutputCoalescer 控制。
/// 隐藏/非活动会话的帧间隔下限（状态仍持续消费与累积，仅降低出站帧频率）。
const HIDDEN_MIN_FRAME_INTERVAL: Duration = Duration::from_millis(200);
/// 终端回滚行数（与旧 xterm 池默认配置保持一致）。
const SCROLLBACK_LINES: usize = 5000;
/// 二进制渲染帧消息类型标识。
pub const WIRE_RENDER_FRAME: u8 = 0x01;

/// 引擎输出回调：由 `/pty` WebSocket 连接实现，负责把帧送入有界出站队列。
pub trait EngineOutputSink: Send + Sync + 'static {
    fn send_text(&self, text: String);
    fn send_binary(&self, bytes: Vec<u8>);
}

/// 引擎命令（由 WS 分发线程 / PTY 输出任务发送给会话线程）。
#[derive(Debug)]
pub enum EngineCommand {
    Output(Vec<u8>),
    Text(String),
    Key(KeyInput),
    Mouse(MouseInput),
    Focus(bool),
    Paste {
        text: String,
        bracketed: bool,
    },
    Resize {
        cols: u16,
        rows: u16,
        cell_width: u32,
        cell_height: u32,
    },
    SetTheme {
        foreground: Option<Rgb>,
        background: Option<Rgb>,
        cursor: Option<Rgb>,
        palette: Option<Vec<Rgb>>,
    },
    Search {
        action: SearchAction,
        query: Option<String>,
    },
    Selection(SelectionAction),
    Scroll(ScrollCommand),
    SetHidden(bool),
    Reset,
    Rekey,
    ForceFrame,
    Terminated,
    Shutdown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchAction {
    Set,
    Next,
    Prev,
    Clear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionAction {
    All,
    Clear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollCommand {
    Top,
    Bottom,
    Delta(i32),
    Row(u64),
}

#[derive(Debug, Clone)]
pub struct KeyInput {
    pub key: u32,
    pub action: KeyAction,
    pub mods: u16,
    pub utf8: Option<String>,
    pub unshifted: Option<u32>,
    pub composing: bool,
    pub win32: Option<Win32Key>,
}

#[derive(Debug, Clone)]
pub struct MouseInput {
    pub action: MouseAction,
    pub button: Option<MouseButton>,
    pub mods: u16,
    pub x: f32,
    pub y: f32,
    pub geometry: Option<MouseGeometry>,
}

enum PtyOp {
    Write(Vec<u8>),
    Resize { cols: u16, rows: u16 },
}

struct EnginePtyEmitter {
    tx: mpsc::Sender<EngineCommand>,
}

#[async_trait::async_trait]
impl PtyEventEmitter for EnginePtyEmitter {
    async fn emit_output(&self, _session_id: &str, data: &[u8]) {
        if self.tx.send(EngineCommand::Output(data.to_vec())).await.is_err() {
            tracing::debug!("terminal engine command queue closed, PTY output dropped");
        }
    }

    async fn emit_terminated(&self, _session_id: &str) {
        let _ = self.tx.send(EngineCommand::Terminated).await;
    }
}

struct EngineSessionHandle {
    tx: mpsc::Sender<EngineCommand>,
    start_tx: Option<std::sync::mpsc::Sender<()>>,
}

/// 终端引擎会话管理器（挂在 `ServerState` 生命周期上）。
pub struct TerminalEngineManager {
    pty: Arc<AsyncSessionManager>,
    sessions: Arc<Mutex<HashMap<String, EngineSessionHandle>>>,
}

impl TerminalEngineManager {
    pub fn new(pty: Arc<AsyncSessionManager>) -> Self {
        Self { pty, sessions: Arc::new(Mutex::new(HashMap::new())) }
    }

    pub fn pty(&self) -> &Arc<AsyncSessionManager> {
        &self.pty
    }

    /// 创建 PTY 会话并为其启动独占引擎线程；返回 sessionId。
    /// 引擎线程先等待 `start()` 信号，以便调用方先把 `created` 帧排入出站队列。
    pub async fn create(
        &self,
        sink: Arc<dyn EngineOutputSink>,
        shell: &str,
        cwd: &str,
        cols: u16,
        rows: u16,
    ) -> Result<String, AppError> {
        let (cmd_tx, cmd_rx) = mpsc::channel::<EngineCommand>(ENGINE_COMMAND_CAPACITY);
        let emitter: Arc<dyn PtyEventEmitter> = Arc::new(EnginePtyEmitter { tx: cmd_tx.clone() });
        let session_id = self.pty.create(emitter, shell, cwd, cols, rows).await?;

        let (pty_op_tx, mut pty_op_rx) = mpsc::unbounded_channel::<PtyOp>();
        let pty_writer = self.pty.clone();
        let writer_sid = session_id.clone();
        tokio::spawn(async move {
            while let Some(op) = pty_op_rx.recv().await {
                match op {
                    PtyOp::Write(bytes) => {
                        if let Err(error) = pty_writer.write_bytes(&writer_sid, &bytes).await {
                            tracing::debug!(
                                session_id = %writer_sid,
                                error = %error,
                                "terminal engine PTY write failed"
                            );
                        }
                    },
                    PtyOp::Resize { cols, rows } => {
                        if let Err(error) = pty_writer.resize(&writer_sid, cols, rows).await {
                            tracing::debug!(
                                session_id = %writer_sid,
                                error = %error,
                                "terminal engine PTY resize failed"
                            );
                        }
                    },
                }
            }
        });

        let (start_tx, start_rx) = std::sync::mpsc::channel::<()>();
        let sessions = self.sessions.clone();
        let thread_sid = session_id.clone();
        let spawn_result = std::thread::Builder::new()
            .name(format!("terminal-engine-{session_id}"))
            .spawn(move || {
                if start_rx.recv().is_err() {
                    return;
                }
                run_engine_thread(thread_sid.clone(), cols, rows, cmd_rx, pty_op_tx, sink);
                if let Ok(mut map) = sessions.lock() {
                    map.remove(&thread_sid);
                }
            });
        if let Err(error) = spawn_result {
            let _ = self.pty.kill(&session_id).await;
            return Err(AppError::Terminal(format!(
                "failed to spawn terminal engine thread: {error}"
            )));
        }

        if let Ok(mut map) = self.sessions.lock() {
            map.insert(
                session_id.clone(),
                EngineSessionHandle { tx: cmd_tx, start_tx: Some(start_tx) },
            );
        }
        Ok(session_id)
    }

    /// 在调用方已排队 `created` 回复后启动引擎线程（发送首帧并开始处理队列）。
    pub fn start(&self, session_id: &str) -> Result<(), AppError> {
        let start_tx = {
            let mut map = self
                .sessions
                .lock()
                .map_err(|_| AppError::Internal("terminal engine registry poisoned".into()))?;
            map.get_mut(session_id).and_then(|handle| handle.start_tx.take())
        };
        match start_tx {
            Some(tx) => {
                tx.send(()).map_err(|_| AppError::Terminal("terminal engine thread exited".into()))
            },
            None => {
                Err(AppError::NotFound(format!("terminal engine session not found: {session_id}")))
            },
        }
    }

    pub async fn send(&self, session_id: &str, command: EngineCommand) -> Result<(), AppError> {
        let tx = {
            let map = self
                .sessions
                .lock()
                .map_err(|_| AppError::Internal("terminal engine registry poisoned".into()))?;
            map.get(session_id).map(|handle| handle.tx.clone()).ok_or_else(|| {
                AppError::NotFound(format!("terminal session not found: {session_id}"))
            })?
        };
        tx.send(command)
            .await
            .map_err(|_| AppError::NotFound(format!("terminal engine thread closed: {session_id}")))
    }

    pub async fn kill(&self, session_id: &str) -> Result<(), AppError> {
        let handle = self.sessions.lock().ok().and_then(|mut map| map.remove(session_id));
        if let Some(handle) = handle {
            let _ = handle.tx.try_send(EngineCommand::Shutdown);
        }
        self.pty.kill(session_id).await
    }

    /// 会话列表诊断读数（使用 PTY 管理器账本；引擎线程自然退出时由 PTY 侧移除）。
    pub async fn list(&self) -> Result<Vec<adl_pty::PtySessionInfo>, AppError> {
        self.pty.list().await
    }
}

fn error_json(session_id: Option<&str>, message: &str) -> String {
    let mut value = json!({ "kind": "error", "message": message });
    if let Some(sid) = session_id {
        value["sessionId"] = Value::String(sid.to_string());
    }
    value.to_string()
}

enum EngineEvent {
    Bell,
    Title(String),
    Pwd(String),
}

impl EngineEvent {
    fn to_json(&self, session_id: &str) -> String {
        match self {
            Self::Bell => json!({ "kind": "bell", "sessionId": session_id }).to_string(),
            Self::Title(title) => {
                json!({ "kind": "title", "sessionId": session_id, "title": title }).to_string()
            },
            Self::Pwd(cwd) => {
                json!({ "kind": "pwd", "sessionId": session_id, "cwd": cwd }).to_string()
            },
        }
    }
}

struct TerminalEngine {
    terminal: Terminal,
    render: RenderState,
    key_encoder: KeyEncoder,
    mouse_encoder: MouseEncoder,
    cols: u16,
    rows: u16,
    cell_width: u32,
    cell_height: u32,
    last_colors: Option<Colors>,
    last_cols: u16,
    last_rows: u16,
    search_query: Option<String>,
    search_index: Option<usize>,
}

impl TerminalEngine {
    fn new(cols: u16, rows: u16) -> Result<Self, String> {
        let mut terminal = Terminal::new(cols, rows).map_err(|e| e.to_string())?;
        let _ = terminal.set_scrollback_lines(Some(SCROLLBACK_LINES));
        #[cfg(windows)]
        let _ = terminal.set_resize_pull_scrollback(false);
        let render = RenderState::new().map_err(|e| e.to_string())?;
        let key_encoder = KeyEncoder::new().map_err(|e| e.to_string())?;
        let mouse_encoder = MouseEncoder::new().map_err(|e| e.to_string())?;
        Ok(Self {
            terminal,
            render,
            key_encoder,
            mouse_encoder,
            cols,
            rows,
            cell_width: 8,
            cell_height: 16,
            last_colors: None,
            last_cols: cols,
            last_rows: rows,
            search_query: None,
            search_index: None,
        })
    }

    fn write_output(&mut self, bytes: &[u8]) {
        self.terminal.write(bytes);
    }

    fn reset(&mut self) {
        self.terminal.reset();
        self.search_query = None;
        self.search_index = None;
    }

    fn rekey(&mut self) -> Result<(), String> {
        self.terminal.reset();
        self.render = RenderState::new().map_err(|e| e.to_string())?;
        self.key_encoder = KeyEncoder::new().map_err(|e| e.to_string())?;
        self.mouse_encoder = MouseEncoder::new().map_err(|e| e.to_string())?;
        self.last_colors = None;
        self.search_query = None;
        self.search_index = None;
        Ok(())
    }

    fn resize(
        &mut self,
        cols: u16,
        rows: u16,
        cell_width: u32,
        cell_height: u32,
    ) -> Result<(), String> {
        self.terminal.resize(cols, rows, cell_width, cell_height).map_err(|e| e.to_string())?;
        self.cols = cols;
        self.rows = rows;
        self.cell_width = cell_width;
        self.cell_height = cell_height;
        Ok(())
    }

    fn set_theme(
        &mut self,
        foreground: Option<Rgb>,
        background: Option<Rgb>,
        cursor: Option<Rgb>,
        palette: Option<Vec<Rgb>>,
    ) -> Result<(), String> {
        let palette_arr = match palette {
            Some(values) if values.len() == 256 => {
                let mut arr = [Rgb::default(); 256];
                arr.copy_from_slice(&values);
                Some(arr)
            },
            Some(values) => {
                return Err(format!("palette must have 256 entries, got {}", values.len()));
            },
            None => None,
        };
        self.terminal
            .set_theme(foreground, background, cursor, palette_arr.as_ref())
            .map_err(|e| e.to_string())
    }

    fn encode_key(&mut self, input: &KeyInput) -> Result<Vec<u8>, String> {
        let mut event = KeyEvent::new().map_err(|e| e.to_string())?;
        event.set_action(input.action).map_err(|e| e.to_string())?;
        event.set_key(input.key).map_err(|e| e.to_string())?;
        event.set_mods(input.mods).map_err(|e| e.to_string())?;
        if let Some(text) = &input.utf8 {
            event.set_utf8(text).map_err(|e| e.to_string())?;
        }
        if let Some(codepoint) = input.unshifted {
            event.set_unshifted_codepoint(codepoint).map_err(|e| e.to_string())?;
        }
        if input.composing {
            event.set_composing(true).map_err(|e| e.to_string())?;
        }
        if let Some(win32) = input.win32 {
            event.set_win32(win32).map_err(|e| e.to_string())?;
        }
        self.key_encoder.sync_from_terminal(&self.terminal).map_err(|e| e.to_string())?;
        self.key_encoder.encode(&event).map_err(|e| e.to_string())
    }

    fn encode_mouse(&mut self, input: &MouseInput) -> Result<Vec<u8>, String> {
        let mut event = MouseEvent::new().map_err(|e| e.to_string())?;
        event.set_action(input.action).map_err(|e| e.to_string())?;
        event.set_button(input.button).map_err(|e| e.to_string())?;
        event.set_mods(input.mods).map_err(|e| e.to_string())?;
        event.set_position(input.x, input.y).map_err(|e| e.to_string())?;
        self.mouse_encoder.sync_from_terminal(&self.terminal).map_err(|e| e.to_string())?;
        if let Some(geometry) = input.geometry {
            self.mouse_encoder.set_geometry(geometry).map_err(|e| e.to_string())?;
        } else {
            let screen_width = self.cols as u32 * self.cell_width;
            let screen_height = self.rows as u32 * self.cell_height;
            self.mouse_encoder
                .set_geometry(MouseGeometry {
                    screen_width,
                    screen_height,
                    cell_width: self.cell_width,
                    cell_height: self.cell_height,
                    ..MouseGeometry::default()
                })
                .map_err(|e| e.to_string())?;
        }
        self.mouse_encoder.encode(&event).map_err(|e| e.to_string())
    }

    fn encode_focus(&self, gained: bool) -> Result<Vec<u8>, String> {
        encode_focus(gained).map_err(|e| e.to_string())
    }

    fn encode_paste(&self, text: &str, bracketed: bool) -> Result<Vec<u8>, String> {
        encode_paste(text, bracketed).map_err(|e| e.to_string())
    }

    fn drain_side_effects(&mut self) -> (Vec<Effect>, Vec<u8>) {
        (self.terminal.take_effects(), self.terminal.take_pty_writes())
    }

    fn run_search(&mut self, action: SearchAction, session_id: &str) -> Value {
        match action {
            SearchAction::Clear => {
                self.search_query = None;
                self.search_index = None;
                empty_search_response(session_id, "")
            },
            SearchAction::Set => {
                let query = self.search_query.clone().unwrap_or_default();
                if query.is_empty() {
                    self.search_index = None;
                    empty_search_response(session_id, "")
                } else {
                    self.search_with(query, SearchNav::Start, None, true, session_id)
                }
            },
            SearchAction::Next | SearchAction::Prev => {
                let Some(query) = self.search_query.clone() else {
                    return empty_search_response(session_id, "");
                };
                let nav =
                    if action == SearchAction::Next { SearchNav::Next } else { SearchNav::Prev };
                self.search_with(query, nav, self.search_index, true, session_id)
            },
        }
    }

    /// 滚动后仅刷新当前视口匹配高亮（不把视口拉回选中项）。
    fn refresh_search_viewport(&mut self, session_id: &str) -> Option<Value> {
        let query = self.search_query.clone()?;
        if query.is_empty() {
            return None;
        }
        let nav = match self.search_index {
            Some(index) => SearchNav::Index(index),
            None => SearchNav::Start,
        };
        Some(self.search_with(query, nav, self.search_index, false, session_id))
    }

    fn search_with(
        &mut self,
        query: String,
        nav: SearchNav,
        previous_index: Option<usize>,
        select_scroll: bool,
        session_id: &str,
    ) -> Value {
        let result = (|| -> Result<(Value, Option<usize>), String> {
            let mut search = self.terminal.search().map_err(|e| e.to_string())?;
            search.set_select_scroll(select_scroll).map_err(|e| e.to_string())?;
            search.set_needle(&query).map_err(|e| e.to_string())?;
            search.run().map_err(|e| e.to_string())?;
            for _ in 0..1024 {
                match search.tick().map_err(|e| e.to_string())? {
                    SearchStatus::Complete => break,
                    _ => search.feed().map_err(|e| e.to_string())?,
                }
            }
            let total = search.total_matches().map_err(|e| e.to_string())?;
            if total == 0 {
                return Ok((empty_search_response(session_id, &query), None));
            }
            let target = match nav {
                SearchNav::Start => 0,
                SearchNav::Next => previous_index.map(|i| (i + 1) % total).unwrap_or(0),
                SearchNav::Prev => {
                    previous_index.map(|i| if i == 0 { total - 1 } else { i - 1 }).unwrap_or(0)
                },
                SearchNav::Index(index) => index.min(total - 1),
            };
            search.select_next().map_err(|e| e.to_string())?;
            if target > 0 {
                let steps_next = target;
                let steps_prev = total - target;
                if steps_next <= steps_prev {
                    for _ in 0..steps_next {
                        search.select_next().map_err(|e| e.to_string())?;
                    }
                } else {
                    for _ in 0..steps_prev {
                        search.select_prev().map_err(|e| e.to_string())?;
                    }
                }
            }
            let index = search.selected_index().map_err(|e| e.to_string())?;
            let selected =
                search.selected_match().map_err(|e| e.to_string())?.map(match_range_json);
            let matches: Vec<Value> = search
                .viewport_matches()
                .map_err(|e| e.to_string())?
                .into_iter()
                .map(match_range_json)
                .collect();
            Ok((
                json!({
                    "kind": "search",
                    "sessionId": session_id,
                    "query": query,
                    "total": total,
                    "index": index,
                    "selected": selected,
                    "matches": matches
                }),
                index,
            ))
        })();
        match result {
            Ok((value, index)) => {
                self.search_index = index;
                value
            },
            Err(message) => {
                let mut value =
                    serde_json::from_str::<Value>(&error_json(Some(session_id), &message))
                        .unwrap_or_else(|_| json!({ "kind": "error", "message": message }));
                value["kind"] = Value::String("search".into());
                value["matches"] = Value::Array(Vec::new());
                value
            },
        }
    }

    fn selection(&mut self, action: SelectionAction) -> Result<(), String> {
        match action {
            SelectionAction::All => self.terminal.select_all().map_err(|e| e.to_string()),
            SelectionAction::Clear => self.terminal.clear_selection().map_err(|e| e.to_string()),
        }
    }

    fn scroll(&mut self, command: ScrollCommand) -> Result<(), String> {
        match command {
            ScrollCommand::Top => self.terminal.scroll_viewport_top().map_err(|e| e.to_string()),
            ScrollCommand::Bottom => {
                self.terminal.scroll_viewport_bottom().map_err(|e| e.to_string())
            },
            ScrollCommand::Delta(delta) => {
                self.terminal.scroll_viewport_delta(delta).map_err(|e| e.to_string())
            },
            ScrollCommand::Row(row) => {
                self.terminal.scroll_viewport_row(row).map_err(|e| e.to_string())
            },
        }
    }

    fn scrollbar_state(&self) -> Result<(u64, u64, u64, bool), String> {
        let scrollbar = self.terminal.scrollbar().map_err(|e| e.to_string())?;
        let mouse = self.terminal.mouse_tracking().map_err(|e| e.to_string())?;
        Ok((scrollbar.total, scrollbar.offset, scrollbar.len, mouse))
    }

    fn render_wire_frame(
        &mut self,
        session_id: &str,
        force_full: bool,
    ) -> Result<Option<Vec<u8>>, String> {
        let dirty = self.render.update(&mut self.terminal).map_err(|e| e.to_string())?;
        if matches!(dirty, Dirty::False) && !force_full {
            return Ok(None);
        }
        let mut full = force_full
            || matches!(dirty, Dirty::Full)
            || self.last_cols != self.cols
            || self.last_rows != self.rows;
        let mut frame = if full {
            self.render.frame(&self.terminal).map_err(|e| e.to_string())?
        } else {
            self.render.dirty_frame(&self.terminal).map_err(|e| e.to_string())?
        };
        if !full && self.last_colors.as_ref() != Some(&frame.colors) {
            full = true;
            frame = self.render.frame(&self.terminal).map_err(|e| e.to_string())?;
        }
        let bytes = encode_render_frame(session_id, &frame, full);
        self.render.clean().map_err(|e| e.to_string())?;
        self.last_colors = Some(frame.colors);
        self.last_cols = frame.cols;
        self.last_rows = frame.rows;
        Ok(Some(bytes))
    }
}

enum SearchNav {
    Start,
    Next,
    Prev,
    Index(usize),
}

fn match_range_json(range: adl_ghostty_vt::MatchRange) -> Value {
    json!({
        "start": { "x": range.start.x, "y": range.start.y },
        "end": { "x": range.end.x, "y": range.end.y }
    })
}

fn empty_search_response(session_id: &str, query: &str) -> Value {
    json!({
        "kind": "search",
        "sessionId": session_id,
        "query": query,
        "total": 0,
        "index": null,
        "selected": null,
        "matches": []
    })
}

fn run_engine_thread(
    session_id: String,
    cols: u16,
    rows: u16,
    mut rx: mpsc::Receiver<EngineCommand>,
    pty_ops: mpsc::UnboundedSender<PtyOp>,
    sink: Arc<dyn EngineOutputSink>,
) {
    let mut engine = match TerminalEngine::new(cols, rows) {
        Ok(engine) => engine,
        Err(message) => {
            sink.send_text(error_json(
                Some(&session_id),
                &format!("terminal engine init failed: {message}"),
            ));
            sink.send_text(json!({ "kind": "terminated", "sessionId": session_id }).to_string());
            return;
        },
    };
    let mut hidden = false;
    let mut pending_force_full = true;
    let mut last_frame_at = Instant::now() - HIDDEN_MIN_FRAME_INTERVAL;
    let mut last_scrollbar: Option<(u64, u64, u64, bool)> = None;
    while let Some(first) = rx.blocking_recv() {
        let mut batch = vec![first];
        while let Ok(next) = rx.try_recv() {
            batch.push(next);
        }
        let mut need_frame = false;
        let mut need_search_refresh = false;
        let mut shutdown = false;
        let mut responses: Vec<String> = Vec::new();
        let mut events: Vec<EngineEvent> = Vec::new();

        for command in batch {
            match command {
                EngineCommand::Output(bytes) => {
                    engine.write_output(&bytes);
                    need_frame = true;
                },
                EngineCommand::Text(text) => {
                    let _ = pty_ops.send(PtyOp::Write(text.into_bytes()));
                },
                EngineCommand::Key(input) => match engine.encode_key(&input) {
                    Ok(bytes) => {
                        let _ = pty_ops.send(PtyOp::Write(bytes));
                    },
                    Err(message) => responses.push(error_json(Some(&session_id), &message)),
                },
                EngineCommand::Mouse(input) => match engine.encode_mouse(&input) {
                    Ok(bytes) => {
                        let _ = pty_ops.send(PtyOp::Write(bytes));
                    },
                    Err(message) => responses.push(error_json(Some(&session_id), &message)),
                },
                EngineCommand::Focus(gained) => match engine.encode_focus(gained) {
                    Ok(bytes) => {
                        let _ = pty_ops.send(PtyOp::Write(bytes));
                    },
                    Err(message) => responses.push(error_json(Some(&session_id), &message)),
                },
                EngineCommand::Paste { text, bracketed } => {
                    let bracketed =
                        bracketed || engine.terminal.mode_enabled(2004).unwrap_or(false);
                    match engine.encode_paste(&text, bracketed) {
                        Ok(bytes) => {
                            let _ = pty_ops.send(PtyOp::Write(bytes));
                        },
                        Err(message) => responses.push(error_json(Some(&session_id), &message)),
                    }
                },
                EngineCommand::Resize { cols, rows, cell_width, cell_height } => {
                    match engine.resize(cols, rows, cell_width, cell_height) {
                        Ok(()) => {
                            let _ = pty_ops.send(PtyOp::Resize { cols, rows });
                            pending_force_full = true;
                            need_frame = true;
                        },
                        Err(message) => responses.push(error_json(Some(&session_id), &message)),
                    }
                },
                EngineCommand::SetTheme { foreground, background, cursor, palette } => {
                    match engine.set_theme(foreground, background, cursor, palette) {
                        Ok(()) => {
                            pending_force_full = true;
                            need_frame = true;
                        },
                        Err(message) => responses.push(error_json(Some(&session_id), &message)),
                    }
                },
                EngineCommand::Search { action, query } => {
                    if action == SearchAction::Set {
                        engine.search_query = query;
                        engine.search_index = None;
                    }
                    let response = engine.run_search(action, &session_id);
                    responses.push(response.to_string());
                    need_frame = true;
                },
                EngineCommand::Selection(action) => match engine.selection(action) {
                    Ok(()) => {
                        need_frame = true;
                    },
                    Err(message) => responses.push(error_json(Some(&session_id), &message)),
                },
                EngineCommand::Scroll(command) => match engine.scroll(command) {
                    Ok(()) => {
                        pending_force_full = true;
                        need_frame = true;
                        need_search_refresh = engine.search_query.is_some();
                    },
                    Err(message) => responses.push(error_json(Some(&session_id), &message)),
                },
                EngineCommand::SetHidden(value) => {
                    hidden = value;
                    if !value {
                        need_frame = true;
                    }
                },
                EngineCommand::Reset => {
                    engine.reset();
                    pending_force_full = true;
                    need_frame = true;
                },
                EngineCommand::Rekey => match engine.rekey() {
                    Ok(()) => {
                        pending_force_full = true;
                        need_frame = true;
                    },
                    Err(message) => responses.push(error_json(Some(&session_id), &message)),
                },
                EngineCommand::ForceFrame => {
                    pending_force_full = true;
                    need_frame = true;
                },
                EngineCommand::Terminated => {
                    // 先发尾帧，再发 terminated（标志位在下方处理）。
                    let flushed = engine.render_wire_frame(&session_id, true);
                    if let Ok(Some(bytes)) = flushed {
                        sink.send_binary(bytes);
                    }
                    let (effects, writes) = engine.drain_side_effects();
                    if !writes.is_empty() {
                        let _ = pty_ops.send(PtyOp::Write(writes));
                    }
                    for effect in effects {
                        responses.push(effect_to_event(effect).to_json(&session_id));
                    }
                    for response in responses.drain(..) {
                        sink.send_text(response);
                    }
                    sink.send_text(
                        json!({ "kind": "terminated", "sessionId": session_id }).to_string(),
                    );
                    return;
                },
                EngineCommand::Shutdown => {
                    shutdown = true;
                },
            }
        }

        let (effects, pty_writes) = engine.drain_side_effects();
        if !pty_writes.is_empty() {
            let _ = pty_ops.send(PtyOp::Write(pty_writes));
        }
        if need_search_refresh {
            if let Some(response) = engine.refresh_search_viewport(&session_id) {
                responses.push(response.to_string());
            }
        }
        for effect in effects {
            events.push(effect_to_event(effect));
        }
        for event in events {
            responses.push(event.to_json(&session_id));
        }
        for response in responses {
            sink.send_text(response);
        }
        if shutdown {
            break;
        }
        if need_frame {
            let now = Instant::now();
            let may_send =
                !hidden || now.duration_since(last_frame_at) >= HIDDEN_MIN_FRAME_INTERVAL;
            if may_send {
                match engine.render_wire_frame(&session_id, pending_force_full) {
                    Ok(Some(bytes)) => {
                        sink.send_binary(bytes);
                        pending_force_full = false;
                        last_frame_at = now;
                    },
                    Ok(None) => {
                        pending_force_full = false;
                    },
                    Err(message) => sink.send_text(error_json(Some(&session_id), &message)),
                }
            }
        }
        if let Ok(state) = engine.scrollbar_state() {
            if last_scrollbar != Some(state) {
                last_scrollbar = Some(state);
                let (total, offset, len, mouse_tracking) = state;
                sink.send_text(
                    json!({
                        "kind": "scrollbar",
                        "sessionId": session_id,
                        "total": total,
                        "offset": offset,
                        "len": len,
                        "mouseTracking": mouse_tracking,
                    })
                    .to_string(),
                );
            }
        }
    }
}

fn effect_to_event(effect: Effect) -> EngineEvent {
    match effect {
        Effect::Bell => EngineEvent::Bell,
        Effect::TitleChanged(title) => EngineEvent::Title(title),
        Effect::PwdChanged(cwd) => EngineEvent::Pwd(cwd),
    }
}

// ---------------------------------------------------------------------------
// 二进制渲染帧编码
// ---------------------------------------------------------------------------

struct ByteWriter {
    buf: Vec<u8>,
}

impl ByteWriter {
    fn new() -> Self {
        Self { buf: Vec::new() }
    }
    fn u8(&mut self, value: u8) {
        self.buf.push(value);
    }
    fn u16(&mut self, value: u16) {
        self.buf.extend_from_slice(&value.to_le_bytes());
    }
    fn u32(&mut self, value: u32) {
        self.buf.extend_from_slice(&value.to_le_bytes());
    }
    fn u64(&mut self, value: u64) {
        self.buf.extend_from_slice(&value.to_le_bytes());
    }
    fn i32(&mut self, value: i32) {
        self.buf.extend_from_slice(&value.to_le_bytes());
    }
    fn rgb(&mut self, value: Rgb) {
        self.buf.extend_from_slice(&[value.r, value.g, value.b]);
    }
    fn text(&mut self, value: &str) {
        let bytes = value.as_bytes();
        let len = u16::try_from(bytes.len()).unwrap_or(u16::MAX);
        self.u16(len);
        self.buf.extend_from_slice(&bytes[..usize::from(len)]);
    }
}

/// 二进制渲染帧布局（小端）：
/// - u8 消息类型 = WIRE_RENDER_FRAME
/// - str sessionId（u16 长度 + UTF-8）
/// - u8 flags（bit0 = full）
/// - u16 cols, u16 rows, u8 dirty（0 false / 1 partial / 2 full）
/// - cursor: u16 viewport_x, i32 viewport_y, u8 flags, u8 style
/// - colors: bg rgb, fg rgb, cursor rgb, u8 cursor_has_value
/// - 仅 full：256 × rgb palette
/// - u16 row_count；每行：i32 y, u8 row_flags（bit0 dirty, bit1 selection），
///   u16 sel_start, u16 sel_end, u16 cell_count；每 cell：text、u16 flags、
///   fg rgb、bg rgb、u8 underline_present + 可选 rgb、u8 selected
/// - u16 image_count；每 placement：18 × u32/u64 字段（见写入顺序）
/// - u64 image_placements_generation
pub fn encode_render_frame(session_id: &str, frame: &Frame, full: bool) -> Vec<u8> {
    let mut w = ByteWriter::new();
    w.u8(WIRE_RENDER_FRAME);
    w.text(session_id);
    w.u8(if full { 1 } else { 0 });
    w.u16(frame.cols);
    w.u16(frame.rows);
    w.u8(match frame.dirty {
        Dirty::False => 0,
        Dirty::Partial => 1,
        Dirty::Full => 2,
    });
    w.u16(frame.cursor.viewport_x);
    w.i32(i32::from(frame.cursor.viewport_y));
    let mut cursor_flags = 0u8;
    if frame.cursor.viewport_has_value {
        cursor_flags |= 1;
    }
    if frame.cursor.wide_tail {
        cursor_flags |= 2;
    }
    if frame.cursor.visible {
        cursor_flags |= 4;
    }
    if frame.cursor.blinking {
        cursor_flags |= 8;
    }
    if frame.cursor.password_input {
        cursor_flags |= 16;
    }
    w.u8(cursor_flags);
    w.u8(match frame.cursor.style {
        CursorStyle::Bar => 0,
        CursorStyle::Block => 1,
        CursorStyle::Underline => 2,
        CursorStyle::BlockHollow => 3,
    });
    w.rgb(frame.colors.background);
    w.rgb(frame.colors.foreground);
    w.rgb(frame.colors.cursor);
    w.u8(u8::from(frame.colors.cursor_has_value));
    if full {
        for color in &frame.colors.palette {
            w.rgb(*color);
        }
    }
    w.u16(frame.rows_data.len() as u16);
    for row in &frame.rows_data {
        w.i32(row.y);
        let mut row_flags = 0u8;
        if row.dirty {
            row_flags |= 1;
        }
        if row.selection.is_some() {
            row_flags |= 2;
        }
        w.u8(row_flags);
        let (sel_start, sel_end) = row.selection.unwrap_or((0, 0));
        w.u16(sel_start);
        w.u16(sel_end);
        w.u16(row.cells.len() as u16);
        for cell in &row.cells {
            w.text(&cell.text);
            w.u16(cell.flags);
            w.rgb(cell.fg);
            w.rgb(cell.bg);
            match cell.underline_color {
                Some(color) => {
                    w.u8(1);
                    w.rgb(color);
                },
                None => w.u8(0),
            }
            w.u8(u8::from(cell.selected));
        }
    }
    w.u16(frame.images.len() as u16);
    for image in &frame.images {
        w.u32(image.protocol);
        w.u32(image.image_id);
        w.u64(image.image_generation);
        w.u32(image.layer);
        w.i32(image.z);
        w.i32(image.viewport_col);
        w.i32(image.viewport_row);
        w.u32(image.grid_cols);
        w.u32(image.grid_rows);
        w.u32(image.cell_offset_x);
        w.u32(image.cell_offset_y);
        w.u32(image.pixel_width);
        w.u32(image.pixel_height);
        w.u32(image.source_x);
        w.u32(image.source_y);
        w.u32(image.source_width);
        w.u32(image.source_height);
        w.u32(image.kitty_placement_id);
        w.u32(image.kitty_kind);
    }
    w.u64(frame.image_placements_generation);
    w.buf
}

/// 将 JSON 键名映射为 libghostty-vt 的 Key 码；未知名称返回 None。
pub fn key_from_name(name: &str) -> Option<u32> {
    let lower = name.to_ascii_lowercase();
    if lower.chars().count() == 1 {
        let ch = lower.chars().next()?;
        return match ch {
            'a' => Some(keys::A),
            'b' => Some(keys::B),
            'c' => Some(keys::C),
            'd' => Some(keys::D),
            'e' => Some(keys::E),
            'f' => Some(keys::F),
            'g' => Some(keys::G),
            'h' => Some(keys::H),
            'i' => Some(keys::I),
            'j' => Some(keys::J),
            'k' => Some(keys::K),
            'l' => Some(keys::L),
            'm' => Some(keys::M),
            'n' => Some(keys::N),
            'o' => Some(keys::O),
            'p' => Some(keys::P),
            'q' => Some(keys::Q),
            'r' => Some(keys::R),
            's' => Some(keys::S),
            't' => Some(keys::T),
            'u' => Some(keys::U),
            'v' => Some(keys::V),
            'w' => Some(keys::W),
            'x' => Some(keys::X),
            'y' => Some(keys::Y),
            'z' => Some(keys::Z),
            '0' => Some(keys::DIGIT_0),
            '1' => Some(keys::DIGIT_1),
            '2' => Some(keys::DIGIT_2),
            '3' => Some(keys::DIGIT_3),
            '4' => Some(keys::DIGIT_4),
            '5' => Some(keys::DIGIT_5),
            '6' => Some(keys::DIGIT_6),
            '7' => Some(keys::DIGIT_7),
            '8' => Some(keys::DIGIT_8),
            '9' => Some(keys::DIGIT_9),
            _ => None,
        };
    }
    Some(match lower.as_str() {
        "backquote" | "backtick" => keys::BACKQUOTE,
        "backslash" => keys::BACKSLASH,
        "bracketleft" | "bracketleftsquare" => keys::BRACKET_LEFT,
        "bracketright" | "bracketrightsquare" => keys::BRACKET_RIGHT,
        "comma" => keys::COMMA,
        "equal" => keys::EQUAL,
        "minus" => keys::MINUS,
        "period" | "dot" => keys::PERIOD,
        "quote" | "apostrophe" => keys::QUOTE,
        "semicolon" => keys::SEMICOLON,
        "slash" => keys::SLASH,
        "intlbackslash" => keys::INTL_BACKSLASH,
        "space" => keys::SPACE,
        "enter" | "return" => keys::ENTER,
        "tab" => keys::TAB,
        "backspace" => keys::BACKSPACE,
        "delete" => keys::DELETE,
        "insert" => keys::INSERT,
        "home" => keys::HOME,
        "end" => keys::END,
        "pageup" => keys::PAGE_UP,
        "pagedown" => keys::PAGE_DOWN,
        "arrowup" | "up" => keys::ARROW_UP,
        "arrowdown" | "down" => keys::ARROW_DOWN,
        "arrowleft" | "left" => keys::ARROW_LEFT,
        "arrowright" | "right" => keys::ARROW_RIGHT,
        "escape" | "esc" => keys::ESCAPE,
        "contextmenu" => keys::CONTEXT_MENU,
        "capslock" => keys::CAPS_LOCK,
        "numlock" => keys::NUM_LOCK,
        "shiftleft" | "shift" => keys::SHIFT_LEFT,
        "shiftright" => keys::SHIFT_RIGHT,
        "controlleft" | "control" | "ctrl" => keys::CONTROL_LEFT,
        "controlright" => keys::CONTROL_RIGHT,
        "altleft" | "alt" => keys::ALT_LEFT,
        "altright" => keys::ALT_RIGHT,
        "metaleft" | "meta" | "super" => keys::META_LEFT,
        "metaright" => keys::META_RIGHT,
        "f1" => keys::F1,
        "f2" => keys::F2,
        "f3" => keys::F3,
        "f4" => keys::F4,
        "f5" => keys::F5,
        "f6" => keys::F6,
        "f7" => keys::F7,
        "f8" => keys::F8,
        "f9" => keys::F9,
        "f10" => keys::F10,
        "f11" => keys::F11,
        "f12" => keys::F12,
        "f13" => keys::F13,
        "f14" => keys::F14,
        "f15" => keys::F15,
        "f16" => keys::F16,
        "f17" => keys::F17,
        "f18" => keys::F18,
        "f19" => keys::F19,
        "f20" => keys::F20,
        "f21" => keys::F21,
        "f22" => keys::F22,
        "f23" => keys::F23,
        "f24" => keys::F24,
        "numpad0" => keys::NUMPAD_0,
        "numpad1" => keys::NUMPAD_1,
        "numpad2" => keys::NUMPAD_2,
        "numpad3" => keys::NUMPAD_3,
        "numpad4" => keys::NUMPAD_4,
        "numpad5" => keys::NUMPAD_5,
        "numpad6" => keys::NUMPAD_6,
        "numpad7" => keys::NUMPAD_7,
        "numpad8" => keys::NUMPAD_8,
        "numpad9" => keys::NUMPAD_9,
        "numpadadd" => keys::NUMPAD_ADD,
        "numpadsubtract" => keys::NUMPAD_SUBTRACT,
        "numpadmultiply" => keys::NUMPAD_MULTIPLY,
        "numpaddivide" => keys::NUMPAD_DIVIDE,
        "numpaddecimal" => keys::NUMPAD_DECIMAL,
        "numpadenter" => keys::NUMPAD_ENTER,
        _ => return None,
    })
}

/// 将修改键名数组解析为 libghostty-vt 的 mods 位掩码。
pub fn parse_mods(value: Option<&Value>) -> u16 {
    let Some(value) = value else {
        return 0;
    };
    if let Some(number) = value.as_u64() {
        return u16::try_from(number).unwrap_or(0);
    }
    let mut result = 0u16;
    if let Some(items) = value.as_array() {
        for item in items {
            let Some(name) = item.as_str() else { continue };
            result |= match name.to_ascii_lowercase().as_str() {
                "shift" => mods::MODS_SHIFT,
                "ctrl" | "control" => mods::MODS_CTRL,
                "alt" | "option" => mods::MODS_ALT,
                "super" | "meta" | "cmd" => mods::MODS_SUPER,
                "capslock" => mods::MODS_CAPS_LOCK,
                "numlock" => mods::MODS_NUM_LOCK,
                "shiftside" => mods::MODS_SHIFT_SIDE,
                "ctrlside" => mods::MODS_CTRL_SIDE,
                "altside" => mods::MODS_ALT_SIDE,
                "superside" => mods::MODS_SUPER_SIDE,
                _ => 0,
            };
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode_frame_rows(bytes: &[u8]) -> Vec<(i32, String)> {
        assert_eq!(bytes[0], WIRE_RENDER_FRAME);
        let mut cursor = 1usize;
        let read_u8 = |c: &mut usize| {
            let v = bytes[*c];
            *c += 1;
            v
        };
        let read_u16 = |c: &mut usize| {
            let v = u16::from_le_bytes([bytes[*c], bytes[*c + 1]]);
            *c += 2;
            v
        };
        let read_u32 = |c: &mut usize| {
            let v = u32::from_le_bytes([bytes[*c], bytes[*c + 1], bytes[*c + 2], bytes[*c + 3]]);
            *c += 4;
            v
        };
        let read_i32 = |c: &mut usize| read_u32(c) as i32;
        let read_bytes = |c: &mut usize, len: usize| {
            let slice = &bytes[*c..*c + len];
            *c += len;
            slice.to_vec()
        };

        let sid_len = read_u16(&mut cursor) as usize;
        let _sid = read_bytes(&mut cursor, sid_len);
        let _flags = read_u8(&mut cursor);
        let _cols = read_u16(&mut cursor);
        let _rows = read_u16(&mut cursor);
        let _dirty = read_u8(&mut cursor);
        cursor += 2 + 4 + 1 + 1; // cursor
        cursor += 3 + 3 + 3 + 1; // colors
        if _flags & 1 != 0 {
            cursor += 256 * 3;
        }
        let row_count = read_u16(&mut cursor) as usize;
        let mut rows = Vec::new();
        for _ in 0..row_count {
            let y = read_i32(&mut cursor);
            let _row_flags = read_u8(&mut cursor);
            cursor += 4; // selection start/end
            let cell_count = read_u16(&mut cursor) as usize;
            let mut text = String::new();
            for _ in 0..cell_count {
                let len = read_u16(&mut cursor) as usize;
                let raw = read_bytes(&mut cursor, len);
                let cell_text = String::from_utf8_lossy(&raw);
                if cell_text.is_empty() {
                    text.push(' ');
                } else {
                    text.push_str(&cell_text);
                }
                cursor += 2 + 3 + 3;
                let underline_present = read_u8(&mut cursor);
                if underline_present != 0 {
                    cursor += 3;
                }
                cursor += 1;
            }
            rows.push((y, text.trim_end().to_string()));
        }
        rows
    }

    #[test]
    fn engine_parses_vt_encodes_frame_deltas_and_effects() {
        let mut engine = TerminalEngine::new(20, 4).expect("engine");
        engine.write_output(b"\x1b]2;Demo title\x07Hello \x1b[1;32mworld\x1b[0m\r\n");
        let (effects, _) = engine.drain_side_effects();
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::TitleChanged(t) if t == "Demo title"))
        );
        let first = engine.render_wire_frame("pty_test", true).expect("first frame").expect("some");
        let rows = decode_frame_rows(&first);
        assert_eq!(rows[0], (0, "Hello world".into()));

        engine.write_output(b"\r\nsecond line");
        let second =
            engine.render_wire_frame("pty_test", false).expect("second frame").expect("some");
        let rows = decode_frame_rows(&second);
        assert!(rows.iter().any(|(_, text)| text.contains("second line")));
    }

    #[test]
    fn engine_encodes_key_with_terminal_modes_and_paste() {
        let mut engine = TerminalEngine::new(20, 4).expect("engine");
        let input = KeyInput {
            key: keys::C,
            action: KeyAction::Press,
            mods: mods::MODS_CTRL,
            utf8: None,
            unshifted: Some('c' as u32),
            composing: false,
            win32: None,
        };
        assert_eq!(engine.encode_key(&input).expect("key"), vec![0x03]);
        engine.write_output(b"\x1b[>1u");
        assert_eq!(engine.encode_key(&input).expect("kitty key"), b"\x1b[99;5u");
        assert_eq!(engine.encode_focus(true).expect("focus"), b"\x1b[I");
        assert_eq!(engine.encode_paste("hi", true).expect("paste"), b"\x1b[200~hi\x1b[201~");
        assert!(!engine.terminal.mode_enabled(2004).expect("mode query"));
        engine.write_output(b"\x1b[?2004h");
        assert!(engine.terminal.mode_enabled(2004).expect("mode query"));
    }

    #[test]
    fn engine_selection_search_and_resize_work() {
        let mut engine = TerminalEngine::new(20, 4).expect("engine");
        engine.write_output(b"alpha beta\r\nalpha gamma\r\n");
        engine.selection(SelectionAction::All).expect("select all");
        let frame = engine.render_wire_frame("pty_test", true).expect("frame").expect("some");
        assert!(!frame.is_empty());
        engine.selection(SelectionAction::Clear).expect("clear");

        engine.search_query = Some("alpha".into());
        let response = engine.run_search(SearchAction::Set, "pty_test");
        assert_eq!(response["total"], 2);
        assert_eq!(response["index"], 0);
        assert_eq!(response["matches"].as_array().map(Vec::len), Some(2));
        let response = engine.run_search(SearchAction::Next, "pty_test");
        assert_eq!(response["total"], 2);
        assert_eq!(response["index"], 1);
        let response = engine.run_search(SearchAction::Prev, "pty_test");
        assert_eq!(response["index"], 0);
        let _ = engine.run_search(SearchAction::Clear, "pty_test");
        engine.resize(30, 6, 8, 16).expect("resize");
        let frame = engine.render_wire_frame("pty_test", false).expect("frame").expect("some");
        assert!(!frame.is_empty());
        let response = engine.run_search(SearchAction::Clear, "pty_test");
        assert_eq!(response["total"], 0);
    }

    #[test]
    fn engine_converts_pwd_bell_and_color_query_replies() {
        let mut engine = TerminalEngine::new(20, 4).expect("engine");
        engine.write_output(b"\x1b]9;9;C:\\work\\repo\x07\x07\x1b[?7$p");
        let (effects, writes) = engine.drain_side_effects();
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::PwdChanged(pwd) if pwd.contains("work"))),
            "OSC 9;9 should surface as PwdChanged, got {effects:?}"
        );
        assert!(
            effects.iter().any(|effect| matches!(effect, Effect::Bell)),
            "BEL should surface as Bell, got {effects:?}"
        );
        assert!(!writes.is_empty(), "color query should produce a PTY reply through write_pty");
    }

    #[test]
    fn engine_scrolls_scrollback_and_reports_scrollbar_state() {
        let mut engine = TerminalEngine::new(20, 4).expect("engine");
        for i in 0..20 {
            engine.write_output(format!("line-{i:02}\r\n").as_bytes());
        }
        let frame = engine.render_wire_frame("pty_test", true).expect("frame").expect("some");
        let rows = decode_frame_rows(&frame);
        assert!(rows.iter().any(|(_, text)| text.contains("line-19")));
        let (total, offset, len, mouse) = engine.scrollbar_state().expect("scrollbar");
        assert!(total > len);
        assert!(!mouse);
        engine.scroll(ScrollCommand::Delta(-10)).expect("scroll up");
        let (_, scrolled_offset, _, _) = engine.scrollbar_state().expect("scrollbar");
        assert!(scrolled_offset < offset);
        let frame = engine.render_wire_frame("pty_test", false).expect("frame").expect("some");
        let rows = decode_frame_rows(&frame);
        assert!(rows.iter().all(|(_, text)| !text.contains("line-19")));
        engine.scroll(ScrollCommand::Bottom).expect("scroll bottom");
        let (_, bottom_offset, _, _) = engine.scrollbar_state().expect("scrollbar");
        assert!(bottom_offset > scrolled_offset);
    }

    #[test]
    fn key_names_and_mods_parse() {
        assert_eq!(key_from_name("Enter"), Some(keys::ENTER));
        assert_eq!(key_from_name("a"), Some(keys::A));
        assert_eq!(key_from_name("ArrowLeft"), Some(keys::ARROW_LEFT));
        assert_eq!(key_from_name("F12"), Some(keys::F12));
        assert!(key_from_name("no-such-key").is_none());
        let mods_value = json!(["ctrl", "shift"]);
        assert_eq!(parse_mods(Some(&mods_value)), mods::MODS_CTRL | mods::MODS_SHIFT);
    }
}
