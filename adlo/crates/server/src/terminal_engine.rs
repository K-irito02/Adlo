//! 后端终端引擎会话：每个 PTY 会话由一个独立线程独占 libghostty-vt 状态。
//!
//! 协议分两类：
//! - JSON 文本帧承载控制消息（kind 与字段见 `pty_ws.rs::dispatch_frame` 与本模块各发送分支，如 EngineEvent、search 回执与主循环事件）。
//! - 二进制帧承载渲染状态（`WIRE_RENDER_FRAME`，首帧全量、后续脏行差分，并含仅光标/可见性变化的 `dirty=0` 空行部分帧）与图片像素帧（`WIRE_IMAGE_FRAME`）。
//!
//! 引擎线程独占 `Terminal` / `RenderState` / `KeyEncoder` / `MouseEncoder`（这些对象
//! 不跨线程共享）；PTY 读取任务把原始输出字节送入有界命令队列形成背压；出站帧经
//! 有界 WebSocket 发送队列阻塞投递，慢客户端会反向暂停引擎与 PTY 读取。

use std::cell::Cell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use adl_errors::AppError;
use adl_ghostty_vt::{
    ClipboardBridge, ClipboardError, Colors, Cursor, CursorStyle, Dirty, Effect, Frame, KeyAction,
    KeyEncoder, KeyEvent, KittyImage, MouseAction, MouseButton, MouseEncoder, MouseEvent,
    MouseGeometry, MouseShape, RenderState, Rgb, Terminal, Win32Key, encode_focus, encode_paste,
    keys, mods,
};
use adl_pty::{AsyncSessionManager, PtyEventEmitter};
use serde_json::{Value, json};
use tokio::sync::mpsc;

/// 引擎命令队列容量：满时 PTY 读取任务等待，形成由 WS 出站队列传导回来的背压。
const ENGINE_COMMAND_CAPACITY: usize = 512;
/// 隐藏/非活动会话的帧与 scrollbar 事件间隔下限（状态仍持续消费与累积，仅降低出站帧频率）。
const HIDDEN_MIN_FRAME_INTERVAL: Duration = Duration::from_millis(200);
/// 同步输出（DEC mode 2026）等待应用结束边界的兜底超时；超时后仍刷新最新画面。
const SYNC_OUTPUT_TIMEOUT: Duration = Duration::from_millis(150);
/// 终端回滚行数（与旧 xterm 池默认配置保持一致）。
const SCROLLBACK_LINES: usize = 5000;
/// Kitty 图片存储上限（字节）：有界缓存，避免图片协议占满内存。
const KITTY_STORAGE_LIMIT_BYTES: u64 = 10 * 1024 * 1024;
/// 二进制渲染帧消息类型标识。
const WIRE_RENDER_FRAME: u8 = 0x01;
/// 二进制图片帧消息类型标识。
const WIRE_IMAGE_FRAME: u8 = 0x02;

/// 引擎输出回调：由 `/pty` WebSocket 连接实现，负责把帧送入有界出站队列。
pub(crate) trait EngineOutputSink: Send + Sync + 'static {
    fn send_text(&self, text: String);
    fn send_binary(&self, bytes: Vec<u8>);
}

/// 引擎命令（由 WS 分发线程 / PTY 输出任务发送给会话线程）。
#[derive(Debug)]
pub(crate) enum EngineCommand {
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
    /// PTY resize 已实际应用（由 reader task 回传）：此时才调整本地终端网格。
    ResizeApplied {
        cols: u16,
        rows: u16,
        error: Option<String>,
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
    AnimationTick,
    Terminated,
    Shutdown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SearchAction {
    Set,
    Next,
    Prev,
    Clear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SelectionAction {
    All,
    Clear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScrollCommand {
    Top,
    Bottom,
    Delta(i32),
    Row(u64),
}

#[derive(Debug, Clone)]
pub(crate) struct KeyInput {
    pub key: u32,
    pub action: KeyAction,
    pub mods: u16,
    pub utf8: Option<String>,
    pub unshifted: Option<u32>,
    pub composing: bool,
    pub win32: Option<Win32Key>,
}

#[derive(Debug, Clone)]
pub(crate) struct MouseInput {
    pub action: MouseAction,
    pub button: Option<MouseButton>,
    pub mods: u16,
    pub x: f32,
    pub y: f32,
    pub geometry: Option<MouseGeometryInput>,
}

/// 前端上报的原始鼠标几何（CSS 像素浮点）。
///
/// 后端编码需要两套表示：单元格模式下用千分比例保留浮点比例，SGR-Pixels
/// （DECSET 1016）直接按真实像素坐标输出。
#[derive(Debug, Clone, Copy)]
pub(crate) struct MouseGeometryInput {
    pub screen_width: f64,
    pub screen_height: f64,
    pub cell_width: f64,
    pub cell_height: f64,
    pub padding_top: f64,
    pub padding_bottom: f64,
    pub padding_left: f64,
    pub padding_right: f64,
}

impl MouseGeometryInput {
    pub(crate) fn scaled(self) -> MouseGeometry {
        self.into_mouse_geometry(1000.0)
    }

    pub(crate) fn rounded(self) -> MouseGeometry {
        self.into_mouse_geometry(1.0)
    }

    fn into_mouse_geometry(self, factor: f64) -> MouseGeometry {
        let dimension = |value: f64| (value * factor).round().clamp(1.0, u32::MAX as f64) as u32;
        let padding = |value: f64| (value * factor).round().clamp(0.0, u32::MAX as f64) as u32;
        MouseGeometry {
            screen_width: dimension(self.screen_width),
            screen_height: dimension(self.screen_height),
            cell_width: dimension(self.cell_width),
            cell_height: dimension(self.cell_height),
            padding_top: padding(self.padding_top),
            padding_bottom: padding(self.padding_bottom),
            padding_left: padding(self.padding_left),
            padding_right: padding(self.padding_right),
        }
    }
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

    async fn emit_resized(&self, _session_id: &str, cols: u16, rows: u16, error: Option<String>) {
        let _ = self.tx.send(EngineCommand::ResizeApplied { cols, rows, error }).await;
    }
}

struct EngineSessionHandle {
    tx: mpsc::Sender<EngineCommand>,
    start_tx: Option<std::sync::mpsc::Sender<()>>,
}

/// 终端引擎会话管理器（挂在 `ServerState` 生命周期上）。
pub(crate) struct TerminalEngineManager {
    pty: Arc<AsyncSessionManager>,
    sessions: Arc<Mutex<HashMap<String, EngineSessionHandle>>>,
}

impl TerminalEngineManager {
    pub(crate) fn new(pty: Arc<AsyncSessionManager>) -> Self {
        Self { pty, sessions: Arc::new(Mutex::new(HashMap::new())) }
    }

    /// 创建 PTY 会话并为其启动独占引擎线程；返回 sessionId。
    /// 引擎线程先等待 `start()` 信号，以便调用方先把 `created` 帧排入出站队列。
    pub(crate) async fn create(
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
        // 定时器只持弱引用：kill/断开后强发送方全部释放时命令队列自然关闭，引擎线程退出。
        let animation_cmd_tx = cmd_tx.downgrade();
        let spawn_result = std::thread::Builder::new()
            .name(format!("terminal-engine-{session_id}"))
            .spawn(move || {
                if start_rx.recv().is_err() {
                    return;
                }
                run_engine_thread(
                    thread_sid.clone(),
                    cols,
                    rows,
                    cmd_rx,
                    animation_cmd_tx,
                    pty_op_tx,
                    sink,
                );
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
    pub(crate) fn start(&self, session_id: &str) -> Result<(), AppError> {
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

    pub(crate) async fn send(
        &self,
        session_id: &str,
        command: EngineCommand,
    ) -> Result<(), AppError> {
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

    pub(crate) async fn kill(&self, session_id: &str) -> Result<(), AppError> {
        let handle = self.sessions.lock().ok().and_then(|mut map| map.remove(session_id));
        if let Some(handle) = handle {
            let _ = handle.tx.try_send(EngineCommand::Shutdown);
        }
        self.pty.kill(session_id).await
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

/// 宿主系统剪贴板操作（测试可注入内存实现，生产使用 Windows 剪贴板）。
type ClipboardWriteOp = Box<dyn Fn(Option<&str>) -> Result<(), AppError>>;
type ClipboardReadOp = Box<dyn Fn() -> Result<Option<String>, AppError>>;

struct ClipboardOps {
    write_text: ClipboardWriteOp,
    read_text: ClipboardReadOp,
}

fn real_clipboard_ops() -> ClipboardOps {
    ClipboardOps {
        write_text: Box::new(|text| match text {
            Some(text) => adl_clipboard::write_text_to_clipboard(text),
            None => adl_clipboard::clear_clipboard(),
        }),
        read_text: Box::new(adl_clipboard::read_text_from_clipboard),
    }
}

fn clipboard_error_of(error: &AppError) -> ClipboardError {
    match error {
        AppError::Timeout(_) => ClipboardError::Busy,
        _ => ClipboardError::Io,
    }
}

/// 构造聚焦门控的 OSC 52 剪贴板桥：未聚焦会话 fail-closed 返回 `Denied`。
fn build_clipboard_bridge(focus: Rc<Cell<bool>>, ops: ClipboardOps) -> ClipboardBridge {
    let ClipboardOps { write_text, read_text } = ops;
    let write_focus = Rc::clone(&focus);
    let read_focus = Rc::clone(&focus);
    ClipboardBridge::new(
        move |text| {
            if !write_focus.get() {
                return Err(ClipboardError::Denied);
            }
            write_text(text).map_err(|error| {
                tracing::warn!(error = %error, "terminal clipboard write failed");
                clipboard_error_of(&error)
            })
        },
        move || {
            if !read_focus.get() {
                return Err(ClipboardError::Denied);
            }
            read_text().map_err(|error| {
                tracing::warn!(error = %error, "terminal clipboard read failed");
                clipboard_error_of(&error)
            })
        },
    )
}

struct TerminalEngine {
    terminal: Terminal,
    render: RenderState,
    key_encoder: KeyEncoder,
    mouse_encoder: MouseEncoder,
    mouse_buttons_pressed: u32,
    cols: u16,
    rows: u16,
    cell_width: u32,
    cell_height: u32,
    last_colors: Option<Colors>,
    last_cursor: Option<Cursor>,
    last_cols: u16,
    last_rows: u16,
    search_query: Option<String>,
    search_index: Option<usize>,
    clock_start: Instant,
    sent_images: HashMap<u32, u64>,
    last_kitty_generation: Option<u64>,
    pending_image_frames: Vec<Vec<u8>>,
    /// 终端输入焦点（仅前台/聚焦会话允许通过 OSC 52 读写系统剪贴板）。
    clipboard_focus: Rc<Cell<bool>>,
}

impl TerminalEngine {
    fn new(cols: u16, rows: u16) -> Result<Self, String> {
        Self::new_with_clipboard(cols, rows, real_clipboard_ops())
    }

    fn new_with_clipboard(cols: u16, rows: u16, ops: ClipboardOps) -> Result<Self, String> {
        let mut terminal = Terminal::new(cols, rows).map_err(|e| e.to_string())?;
        terminal.set_default_cursor_blink(true).map_err(|e| e.to_string())?;
        let _ = terminal.set_scrollback_lines(Some(SCROLLBACK_LINES));
        let _ = terminal.set_kitty_image_storage_limit(Some(KITTY_STORAGE_LIMIT_BYTES));
        #[cfg(windows)]
        let _ = terminal.set_resize_pull_scrollback(false);
        // OSC 52 / Kitty 剪贴板桥：默认 fail-closed，仅收到 Focus(true) 的聚焦会话可读写。
        let clipboard_focus = Rc::new(Cell::new(false));
        terminal.set_clipboard_bridge(build_clipboard_bridge(Rc::clone(&clipboard_focus), ops));
        let render = RenderState::new().map_err(|e| e.to_string())?;
        let key_encoder = KeyEncoder::new().map_err(|e| e.to_string())?;
        let mut mouse_encoder = MouseEncoder::new().map_err(|e| e.to_string())?;
        mouse_encoder.set_track_last_cell(true).map_err(|e| e.to_string())?;
        mouse_encoder.set_any_button_pressed(false).map_err(|e| e.to_string())?;
        let initial_kitty_generation = terminal.kitty_generation().map_err(|e| e.to_string())?;
        Ok(Self {
            terminal,
            render,
            key_encoder,
            mouse_encoder,
            mouse_buttons_pressed: 0,
            cols,
            rows,
            cell_width: 8,
            cell_height: 16,
            last_colors: None,
            last_cursor: None,
            last_cols: cols,
            last_rows: rows,
            search_query: None,
            search_index: None,
            clock_start: Instant::now(),
            sent_images: HashMap::new(),
            last_kitty_generation: initial_kitty_generation,
            pending_image_frames: Vec::new(),
            clipboard_focus,
        })
    }

    fn write_output(&mut self, bytes: &[u8]) {
        self.terminal.write(bytes);
    }

    fn reset(&mut self) {
        self.terminal.reset();
        self.search_query = None;
        self.search_index = None;
        self.sent_images.clear();
        self.last_kitty_generation = None;
        self.pending_image_frames.clear();
    }

    fn rekey(&mut self) -> Result<(), String> {
        self.terminal.reset();
        self.render = RenderState::new().map_err(|e| e.to_string())?;
        self.key_encoder = KeyEncoder::new().map_err(|e| e.to_string())?;
        let mut mouse_encoder = MouseEncoder::new().map_err(|e| e.to_string())?;
        mouse_encoder.set_track_last_cell(true).map_err(|e| e.to_string())?;
        mouse_encoder.set_any_button_pressed(false).map_err(|e| e.to_string())?;
        self.mouse_encoder = mouse_encoder;
        self.mouse_buttons_pressed = 0;
        self.last_colors = None;
        self.last_cursor = None;
        self.search_query = None;
        self.search_index = None;
        self.sent_images.clear();
        self.last_kitty_generation = None;
        self.pending_image_frames.clear();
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
        // `sync_from_terminal` 会把 WIN32_INPUT 重置为 false；只有应用显式开启
        // win32-input-mode（CSI ? 9001 h）且客户端提供了 Windows 键事件元数据时才启用，
        // 让未请求该协议的 shell/应用继续走传统 VT/kitty 编码。
        if input.win32.is_some() && self.terminal.mode_enabled(9001).unwrap_or(false) {
            self.key_encoder.set_win32_input(true).map_err(|e| e.to_string())?;
        }
        self.key_encoder.encode(&event).map_err(|e| e.to_string())
    }

    fn encode_mouse(&mut self, input: &MouseInput) -> Result<Vec<u8>, String> {
        let mut event = MouseEvent::new().map_err(|e| e.to_string())?;
        event.set_action(input.action).map_err(|e| e.to_string())?;
        event.set_button(input.button).map_err(|e| e.to_string())?;
        event.set_mods(input.mods).map_err(|e| e.to_string())?;
        let pixel_format = self.terminal.mode_enabled(1016).unwrap_or(false);
        let scaled = !pixel_format && input.geometry.is_some();
        let factor = if scaled { 1000.0 } else { 1.0 };
        event
            .set_position(input.x * factor as f32, input.y * factor as f32)
            .map_err(|e| e.to_string())?;
        self.mouse_encoder.sync_from_terminal(&self.terminal).map_err(|e| e.to_string())?;
        if let Some(geometry) = input.geometry {
            let geometry = if scaled { geometry.scaled() } else { geometry.rounded() };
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
        match input.action {
            MouseAction::Press => {
                if input.button.is_some() {
                    self.mouse_buttons_pressed = self.mouse_buttons_pressed.saturating_add(1);
                }
            },
            MouseAction::Release => {
                if input.button.is_some() {
                    self.mouse_buttons_pressed = self.mouse_buttons_pressed.saturating_sub(1);
                }
            },
            MouseAction::Motion => {},
        }
        self.mouse_encoder
            .set_any_button_pressed(self.mouse_buttons_pressed > 0)
            .map_err(|e| e.to_string())?;
        self.mouse_encoder.encode(&event).map_err(|e| e.to_string())
    }

    fn encode_focus(&self, gained: bool) -> Result<Vec<u8>, String> {
        encode_focus(gained).map_err(|e| e.to_string())
    }

    /// 应用焦点变化：同步剪贴板门控并向 PTY 编码 focus 事件（`EngineCommand::Focus` 的焦点编码与剪贴板门控共走该入口）。
    fn apply_focus(&mut self, gained: bool) -> Result<Vec<u8>, String> {
        self.clipboard_focus.set(gained);
        self.encode_focus(gained)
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
            // run() 阻塞完成全量搜索；视口变化后通过新建 Search 实例重放即可刷新 matches。
            search.run().map_err(|e| e.to_string())?;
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
            Err(message) => search_error_response(session_id, &message),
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

    /// 用户输入（按键/文本/粘贴）时若视口不在底部则回到底部（Ghostty 默认 keystroke 行为）。
    fn scroll_to_bottom_on_user_input(&mut self) -> bool {
        let Ok(scrollbar) = self.terminal.scrollbar() else {
            return false;
        };
        if scrollbar.offset.saturating_add(scrollbar.len) >= scrollbar.total {
            return false;
        }
        self.terminal.scroll_viewport_bottom().is_ok()
    }

    fn now_ms(&self) -> u64 {
        self.clock_start.elapsed().as_millis() as u64
    }

    /// Advance active Kitty animations and return the next due timestamp on
    /// the same monotonic clock; hidden sessions skip the tick.
    fn sync_kitty_animation(&mut self, hidden: bool) -> Result<Option<u64>, String> {
        self.sync_kitty_animation_at(self.now_ms(), hidden)
    }

    fn sync_kitty_animation_at(
        &mut self,
        now_ms: u64,
        hidden: bool,
    ) -> Result<Option<u64>, String> {
        if hidden {
            return Ok(None);
        }
        self.terminal.tick_kitty_animations(now_ms).map_err(|e| e.to_string())
    }

    fn take_image_frames(&mut self) -> Vec<Vec<u8>> {
        std::mem::take(&mut self.pending_image_frames)
    }

    fn collect_image_frames(&mut self, session_id: &str, frame: &Frame) {
        let mut active = HashSet::new();
        for placement in &frame.images {
            if !active.insert(placement.image_id) {
                continue;
            }
            if self.sent_images.get(&placement.image_id) == Some(&placement.image_generation) {
                continue;
            }
            match self.terminal.kitty_image(placement.image_id) {
                Ok(Some(image)) => {
                    if image.pixels.is_empty() || image.generation != placement.image_generation {
                        continue;
                    }
                    self.pending_image_frames.push(encode_image_frame(
                        session_id,
                        placement.image_id,
                        &image,
                    ));
                    self.sent_images.insert(placement.image_id, image.generation);
                },
                Ok(None) => {},
                Err(error) => tracing::warn!(
                    session_id = %session_id,
                    image_id = placement.image_id,
                    error = %error,
                    "terminal engine failed to read kitty image"
                ),
            }
        }
        self.sent_images.retain(|image_id, _| active.contains(image_id));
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
        self.pending_image_frames.clear();
        let storage_generation = self.terminal.kitty_generation().map_err(|e| e.to_string())?;
        let images_changed =
            storage_generation.is_some() && storage_generation != self.last_kitty_generation;
        let dirty = self.render.update(&mut self.terminal).map_err(|e| e.to_string())?;
        let cursor = self.render.cursor().map_err(|e| e.to_string())?;
        let cursor_changed =
            matches!(dirty, Dirty::False) && self.last_cursor.as_ref() != Some(&cursor);
        if matches!(dirty, Dirty::False) && !force_full && !images_changed && !cursor_changed {
            return Ok(None);
        }
        let mut full = force_full
            || matches!(dirty, Dirty::Full)
            || self.last_cols != self.cols
            || self.last_rows != self.rows
            || images_changed;
        let mut frame = if full {
            self.render.frame().map_err(|e| e.to_string())?
        } else {
            self.render.dirty_frame().map_err(|e| e.to_string())?
        };
        if !full && self.last_colors.as_ref() != Some(&frame.colors) {
            full = true;
            frame = self.render.frame().map_err(|e| e.to_string())?;
        }
        self.collect_image_frames(session_id, &frame);
        let bytes = encode_render_frame(session_id, &frame, full);
        self.render.clean().map_err(|e| e.to_string())?;
        self.last_colors = Some(frame.colors);
        self.last_cursor = Some(frame.cursor);
        self.last_cols = frame.cols;
        self.last_rows = frame.rows;
        self.last_kitty_generation = storage_generation;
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

fn search_error_response(session_id: &str, message: &str) -> Value {
    json!({
        "kind": "error",
        "sessionId": session_id,
        "message": message,
    })
}

fn spawn_animation_timer(
    cmd_tx: mpsc::WeakSender<EngineCommand>,
) -> std::sync::mpsc::Sender<Option<Duration>> {
    let (schedule_tx, schedule_rx) = std::sync::mpsc::channel::<Option<Duration>>();
    let _ = std::thread::Builder::new().name("terminal-animation-timer".into()).spawn(move || {
        let mut deadline: Option<Instant> = None;
        loop {
            let message = match deadline {
                Some(due) => {
                    let wait = due.saturating_duration_since(Instant::now());
                    match schedule_rx.recv_timeout(wait) {
                        Ok(message) => Ok(message),
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Err(()),
                        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                },
                None => match schedule_rx.recv() {
                    Ok(message) => Ok(message),
                    Err(_) => break,
                },
            };
            match message {
                Ok(Some(delay)) => {
                    deadline = Some(Instant::now() + delay);
                },
                Ok(None) => {
                    deadline = None;
                },
                Err(()) => {
                    deadline = None;
                    let Some(cmd_tx) = cmd_tx.upgrade() else {
                        break;
                    };
                    if cmd_tx.blocking_send(EngineCommand::AnimationTick).is_err() {
                        break;
                    }
                },
            }
        }
    });
    schedule_tx
}

fn run_engine_thread(
    session_id: String,
    cols: u16,
    rows: u16,
    rx: mpsc::Receiver<EngineCommand>,
    animation_cmd_tx: mpsc::WeakSender<EngineCommand>,
    pty_ops: mpsc::UnboundedSender<PtyOp>,
    sink: Arc<dyn EngineOutputSink>,
) {
    run_engine_thread_with_clock(
        session_id,
        cols,
        rows,
        rx,
        animation_cmd_tx,
        pty_ops,
        sink,
        Instant::now,
    );
}

fn run_engine_thread_with_clock<F: FnMut() -> Instant>(
    session_id: String,
    cols: u16,
    rows: u16,
    mut rx: mpsc::Receiver<EngineCommand>,
    animation_cmd_tx: mpsc::WeakSender<EngineCommand>,
    pty_ops: mpsc::UnboundedSender<PtyOp>,
    sink: Arc<dyn EngineOutputSink>,
    mut now_fn: F,
) {
    let schedule_tx = spawn_animation_timer(animation_cmd_tx);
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
    let initial_now = now_fn();
    let mut hidden = false;
    let mut pending_force_full = true;
    let mut last_frame_at = initial_now - HIDDEN_MIN_FRAME_INTERVAL;
    let mut last_scrollbar: Option<(u64, u64, u64, bool)> = None;
    let mut last_scrollbar_sent_at = initial_now - HIDDEN_MIN_FRAME_INTERVAL;
    let mut last_mouse_shape = MouseShape::Text;
    let mut mouse_shape_announced = false;
    let mut replay_control_state = false;
    let mut sync_output_deadline: Option<Instant> = None;
    let mut sync_output_force_flush = false;
    // Resize 与异步 PTY resize 的确认队列（FIFO）：本地网格只在 PTY 实际 resize 后调整。
    let mut pending_resizes: VecDeque<(u16, u16, u32, u32)> = VecDeque::new();
    'engine: loop {
        let first = if let Some(deadline) = sync_output_deadline {
            // tokio mpsc 的同步接收没有 recv_timeout：同步输出挂起期间用 1ms 轮询等待边界/超时。
            loop {
                match rx.try_recv() {
                    Ok(command) => break Some(command),
                    Err(tokio::sync::mpsc::error::TryRecvError::Disconnected) => break 'engine,
                    Err(tokio::sync::mpsc::error::TryRecvError::Empty) => {
                        let now = now_fn();
                        if now >= deadline {
                            sync_output_deadline = None;
                            sync_output_force_flush = true;
                            break None;
                        }
                        let remaining = deadline.saturating_duration_since(now);
                        std::thread::sleep(remaining.min(Duration::from_millis(1)));
                    },
                }
            }
        } else {
            match rx.blocking_recv() {
                Some(command) => Some(command),
                None => break 'engine,
            }
        };
        let mut batch = Vec::new();
        if let Some(first) = first {
            batch.push(first);
        }
        while let Ok(next) = rx.try_recv() {
            batch.push(next);
        }
        let mut need_frame = sync_output_force_flush;
        let mut need_search_refresh = false;
        let mut animation_ticked = false;
        let mut shutdown = false;
        let mut responses: Vec<String> = Vec::new();
        let mut events: Vec<EngineEvent> = Vec::new();

        for command in batch {
            match command {
                EngineCommand::Output(bytes) => {
                    engine.write_output(&bytes);
                    need_frame = true;
                    need_search_refresh = engine.search_query.is_some();
                },
                EngineCommand::Text(text) => {
                    let has_output = !text.is_empty();
                    let _ = pty_ops.send(PtyOp::Write(text.into_bytes()));
                    if has_output && engine.scroll_to_bottom_on_user_input() {
                        pending_force_full = true;
                        need_frame = true;
                        need_search_refresh = engine.search_query.is_some();
                    }
                },
                EngineCommand::Key(input) => match engine.encode_key(&input) {
                    Ok(bytes) => {
                        let has_output = !bytes.is_empty();
                        let _ = pty_ops.send(PtyOp::Write(bytes));
                        if has_output && engine.scroll_to_bottom_on_user_input() {
                            pending_force_full = true;
                            need_frame = true;
                            need_search_refresh = engine.search_query.is_some();
                        }
                    },
                    Err(message) => responses.push(error_json(Some(&session_id), &message)),
                },
                EngineCommand::Mouse(input) => match engine.encode_mouse(&input) {
                    Ok(bytes) => {
                        let _ = pty_ops.send(PtyOp::Write(bytes));
                    },
                    Err(message) => responses.push(error_json(Some(&session_id), &message)),
                },
                EngineCommand::Focus(gained) => match engine.apply_focus(gained) {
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
                            let has_output = !bytes.is_empty();
                            let _ = pty_ops.send(PtyOp::Write(bytes));
                            if has_output && engine.scroll_to_bottom_on_user_input() {
                                pending_force_full = true;
                                need_frame = true;
                                need_search_refresh = engine.search_query.is_some();
                            }
                        },
                        Err(message) => responses.push(error_json(Some(&session_id), &message)),
                    }
                },
                EngineCommand::Resize { cols, rows, cell_width, cell_height } => {
                    // 收到命令时不立刻改本地网格：PTY reader 可能还持有旧几何输出，
                    // 先让它在 resize 前 flush，再等 ResizeApplied 确认后改网格。
                    pending_resizes.push_back((cols, rows, cell_width, cell_height));
                    tracing::debug!(
                        cols,
                        rows,
                        pending = pending_resizes.len(),
                        "terminal engine: resize queued until PTY ack"
                    );
                    let _ = pty_ops.send(PtyOp::Resize { cols, rows });
                },
                EngineCommand::ResizeApplied { cols, rows, error } => {
                    let expected = pending_resizes.pop_front();
                    if let Some(error) = error {
                        tracing::warn!(%cols, %rows, %error, "terminal engine PTY resize failed");
                    } else if let Some((queued_cols, queued_rows, cell_width, cell_height)) =
                        expected
                    {
                        let (cols, rows) = (queued_cols, queued_rows);
                        match engine.resize(cols, rows, cell_width, cell_height) {
                            Ok(()) => {
                                tracing::debug!(
                                    cols,
                                    rows,
                                    "terminal engine: resize applied after PTY ack"
                                );
                                pending_force_full = true;
                                need_frame = true;
                            },
                            Err(message) => responses.push(error_json(Some(&session_id), &message)),
                        }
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
                        pending_force_full = true;
                        need_frame = true;
                        need_search_refresh = engine.search_query.is_some();
                        // 前端视图可能重挂（切标签/重新可见）；全量帧之外还需重放
                        // mouseTracking 与 OSC 22 mouseShape 控制状态。
                        replay_control_state = true;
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
                EngineCommand::AnimationTick => {
                    animation_ticked = true;
                },
                EngineCommand::Terminated => {
                    // 先发尾帧，再发 terminated。
                    let flushed = engine.render_wire_frame(&session_id, true);
                    if let Ok(Some(bytes)) = flushed {
                        for image_frame in engine.take_image_frames() {
                            sink.send_binary(image_frame);
                        }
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
        let now = now_fn();
        let may_send_frame =
            !hidden || now.duration_since(last_frame_at) >= HIDDEN_MIN_FRAME_INTERVAL;
        if need_search_refresh && may_send_frame {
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
        if animation_ticked && !hidden {
            pending_force_full = true;
            need_frame = true;
        }
        match engine.sync_kitty_animation(hidden) {
            Ok(Some(next_ms)) => {
                let now_ms = engine.now_ms();
                let delay = Duration::from_millis(next_ms.saturating_sub(now_ms).max(1));
                let _ = schedule_tx.send(Some(delay));
            },
            Ok(None) => {
                let _ = schedule_tx.send(None);
            },
            Err(message) => {
                let _ = schedule_tx.send(None);
                sink.send_text(error_json(Some(&session_id), &message));
            },
        }
        if need_frame && may_send_frame {
            // 同步输出（DEC ?2026h/l）：边界内不发送中间帧，避免拖拽选区/重绘撕裂；
            // 应用忘记发送 ?2026l 时以 SYNC_OUTPUT_TIMEOUT 兜底刷新。
            let synchronized = engine.terminal.mode_enabled(2026).unwrap_or(false);
            if synchronized && !sync_output_force_flush {
                if sync_output_deadline.is_none() {
                    sync_output_deadline = Some(now + SYNC_OUTPUT_TIMEOUT);
                }
            } else {
                match engine.render_wire_frame(&session_id, pending_force_full) {
                    Ok(Some(bytes)) => {
                        for image_frame in engine.take_image_frames() {
                            sink.send_binary(image_frame);
                        }
                        sink.send_binary(bytes);
                        pending_force_full = false;
                        last_frame_at = now;
                    },
                    Ok(None) => {},
                    Err(message) => sink.send_text(error_json(Some(&session_id), &message)),
                }
                sync_output_deadline = None;
                sync_output_force_flush = false;
            }
        }
        if let Ok(state) = engine.scrollbar_state() {
            let scrollbar_may_send =
                !hidden || now.duration_since(last_scrollbar_sent_at) >= HIDDEN_MIN_FRAME_INTERVAL;
            if (last_scrollbar != Some(state) || replay_control_state) && scrollbar_may_send {
                last_scrollbar = Some(state);
                last_scrollbar_sent_at = now;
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
        if let Ok(shape) = engine.terminal.mouse_shape() {
            let changed = shape != last_mouse_shape;
            if changed {
                last_mouse_shape = shape;
                // 初始 Text 是 libghostty 默认值，不代表应用发过 OSC 22；
                // 只有观察到应用请求过形状后才广播，避免普通 shell 被污染。
                if shape != MouseShape::Text || mouse_shape_announced {
                    mouse_shape_announced = true;
                    sink.send_text(
                        json!({
                            "kind": "mouseShape",
                            "sessionId": session_id,
                            "shape": shape.css_name(),
                        })
                        .to_string(),
                    );
                }
            } else if replay_control_state && mouse_shape_announced {
                sink.send_text(
                    json!({
                        "kind": "mouseShape",
                        "sessionId": session_id,
                        "shape": shape.css_name(),
                    })
                    .to_string(),
                );
            }
        }
        replay_control_state = false;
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

/// 二进制图片帧布局（小端）：
/// - u8 消息类型 = WIRE_IMAGE_FRAME
/// - str sessionId
/// - u32 image_id
/// - u64 generation
/// - u32 width, u32 height
/// - u8 format（0 RGB / 1 RGBA / 3 GrayAlpha / 4 Gray）
/// - u32 pixel_bytes_len
/// - bytes pixels
fn encode_image_frame(session_id: &str, image_id: u32, image: &KittyImage) -> Vec<u8> {
    let mut w = ByteWriter::new();
    w.u8(WIRE_IMAGE_FRAME);
    w.text(session_id);
    w.u32(image_id);
    w.u64(image.generation);
    w.u32(image.width);
    w.u32(image.height);
    w.u8(image.format as u8);
    w.u32(image.pixels.len() as u32);
    w.buf.extend_from_slice(&image.pixels);
    w.buf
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
/// - u16 image_count；每 placement 共 19 个字段（protocol、image_id、image_generation、
///   layer、z、viewport_col、viewport_row、grid_cols、grid_rows、cell_offset_x、
///   cell_offset_y、pixel_width、pixel_height、source_x、source_y、source_width、
///   source_height、kitty_placement_id、kitty_kind；各字段编码类型以本函数写入顺序为准）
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
pub(crate) fn key_from_name(name: &str) -> Option<u32> {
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
pub(crate) fn parse_mods(value: Option<&Value>) -> u16 {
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

    fn decode_frame_cursor(bytes: &[u8]) -> (bool, u8, u16, i32, u8) {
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
        let read_i32 = |c: &mut usize| {
            let v = i32::from_le_bytes([bytes[*c], bytes[*c + 1], bytes[*c + 2], bytes[*c + 3]]);
            *c += 4;
            v
        };
        let sid_len = read_u16(&mut cursor) as usize;
        cursor += sid_len;
        let flags = read_u8(&mut cursor);
        let _cols = read_u16(&mut cursor);
        let _rows = read_u16(&mut cursor);
        let dirty = read_u8(&mut cursor);
        let x = read_u16(&mut cursor);
        let y = read_i32(&mut cursor);
        let cursor_flags = read_u8(&mut cursor);
        (flags & 1 != 0, dirty, x, y, cursor_flags)
    }

    #[test]
    fn engine_sends_cursor_only_frames_for_cup_and_visibility() {
        let mut engine = TerminalEngine::new(20, 4).expect("engine");
        engine.write_output(b"hello");
        let first =
            engine.render_wire_frame("pty_test", true).expect("initial frame").expect("some");
        assert_eq!(decode_frame_cursor(&first).2, 5);
        assert!(engine.render_wire_frame("pty_test", false).expect("idle").is_none());

        engine.write_output(b"\x1b[1;3H");
        let moved = engine
            .render_wire_frame("pty_test", false)
            .expect("cursor move frame")
            .expect("cursor-only frame must be emitted");
        let (full, dirty, x, y, cursor_flags) = decode_frame_cursor(&moved);
        assert!(!full);
        assert_eq!(dirty, 0);
        assert_eq!((x, y), (2, 0));
        assert_eq!(cursor_flags & 4, 4);
        assert!(decode_frame_rows(&moved).is_empty());
        assert!(engine.render_wire_frame("pty_test", false).expect("settled").is_none());

        engine.write_output(b"\x1b[?25l");
        let hidden = engine
            .render_wire_frame("pty_test", false)
            .expect("hide frame")
            .expect("cursor visibility frame");
        assert_eq!(decode_frame_cursor(&hidden).4 & 4, 0);

        engine.write_output(b"\x1b[?25h");
        let shown = engine
            .render_wire_frame("pty_test", false)
            .expect("show frame")
            .expect("cursor visibility frame");
        assert_eq!(decode_frame_cursor(&shown).4 & 4, 4);
        assert!(engine.render_wire_frame("pty_test", false).expect("settled").is_none());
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
    fn clipboard_bridge_is_fail_closed_until_focus_and_maps_errors() {
        use std::cell::RefCell;

        let writes = Rc::new(RefCell::new(Vec::<Option<String>>::new()));
        let read_calls = Rc::new(Cell::new(0u32));
        let writes_for_op = Rc::clone(&writes);
        let read_calls_for_op = Rc::clone(&read_calls);
        let mut engine = TerminalEngine::new_with_clipboard(
            20,
            4,
            ClipboardOps {
                write_text: Box::new(move |text| {
                    writes_for_op.borrow_mut().push(text.map(str::to_string));
                    Ok(())
                }),
                read_text: Box::new(move || {
                    read_calls_for_op.set(read_calls_for_op.get() + 1);
                    Ok(Some("Paste".to_string()))
                }),
            },
        )
        .expect("engine");
        assert!(!engine.clipboard_focus.get(), "未聚焦会话默认不得访问剪贴板");

        // 通过 Focus 边界保持失焦：本用例断言 mock 剪贴板读写调用计数为 0。
        engine.apply_focus(false).expect("focus lost bytes");
        engine.write_output(b"\x1b]52;c;SGVsbG8=\x07\x1b]52;c;?\x07");
        assert!(writes.borrow().is_empty());
        assert_eq!(read_calls.get(), 0);

        // Focus(true)：写恢复，读返回 base64 文本。
        engine.apply_focus(true).expect("focus gained bytes");
        let _ = engine.drain_side_effects();
        engine.write_output(b"\x1b]52;c;SGVsbG8=\x07");
        assert_eq!(writes.borrow().as_slice(), &[Some("Hello".to_string())]);
        engine.write_output(b"\x1b]52;c;?\x07");
        assert_eq!(read_calls.get(), 1);
        let (_, pty_writes) = engine.drain_side_effects();
        let reply = String::from_utf8_lossy(&pty_writes).into_owned();
        assert!(reply.contains("52;c;UGFzdGU="), "read reply should carry base64, got {reply:?}");

        // Focus(false)：读写重新被拒绝，证明 Focus 接线更新了门控。
        engine.apply_focus(false).expect("focus lost bytes");
        engine.write_output(b"\x1b]52;c;Q2xlYXI=\x07\x1b]52;c;?\x07");
        assert_eq!(writes.borrow().len(), 1);
        assert_eq!(read_calls.get(), 1);

        assert_eq!(
            clipboard_error_of(&AppError::Timeout("clipboard busy".into())),
            ClipboardError::Busy
        );
        assert_eq!(
            clipboard_error_of(&AppError::Io("clipboard failed".into())),
            ClipboardError::Io
        );
    }

    #[test]
    fn engine_encodes_plain_text_keys_to_pty_bytes() {
        let mut engine = TerminalEngine::new(20, 4).expect("engine");
        for (key, text, codepoint) in
            [(keys::A, "a", 97), (keys::DIGIT_0, "0", 48), (keys::SPACE, " ", 32)]
        {
            let input = KeyInput {
                key,
                action: KeyAction::Press,
                mods: 0,
                utf8: Some(text.to_string()),
                unshifted: Some(codepoint),
                composing: false,
                win32: None,
            };
            assert_eq!(engine.encode_key(&input).expect("key"), text.as_bytes());
        }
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
    fn engine_encodes_win32_key_records_only_with_client_metadata_and_terminal_mode() {
        let mut engine = TerminalEngine::new(20, 4).expect("engine");
        let win32 = Win32Key {
            virtual_key: 0x43,
            scan_code: 0x2E,
            extended: false,
            has_unicode_char: true,
            unicode_char: 99,
        };
        let input = KeyInput {
            key: keys::C,
            action: KeyAction::Press,
            mods: mods::MODS_CTRL,
            utf8: None,
            unshifted: Some('c' as u32),
            composing: false,
            win32: Some(win32),
        };
        // Terminal has not requested win32-input-mode (?9001h): metadata alone must not
        // switch the encoder into win32 records.
        assert_eq!(engine.encode_key(&input).expect("vt key"), vec![0x03]);
        engine.write_output(b"\x1b[?9001h");
        let encoded = engine.encode_key(&input).expect("win32 key");
        assert_eq!(encoded, b"\x1b[67;46;99;1;8;1_");
        let plain = KeyInput { win32: None, ..input };
        assert_eq!(engine.encode_key(&plain).expect("vt key"), vec![0x03]);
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
    fn search_error_response_keeps_error_frame_contract() {
        let response = search_error_response("pty_test", "search failed");
        assert_eq!(response["kind"], "error");
        assert_eq!(response["sessionId"], "pty_test");
        assert_eq!(response["message"], "search failed");
        assert!(response.get("matches").is_none());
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
    fn engine_enables_default_cursor_blink_and_keeps_it_across_resets() {
        let mut engine = TerminalEngine::new(20, 4).expect("engine");
        assert!(engine.terminal.mode_enabled(12).expect("mode 12"));
        engine.write_output(b"\x1b[2 q");
        assert!(!engine.terminal.mode_enabled(12).expect("steady"));
        engine.write_output(b"\x1b[1 q");
        assert!(engine.terminal.mode_enabled(12).expect("blinking"));
        engine.write_output(b"\x1bc");
        assert!(engine.terminal.mode_enabled(12).expect("ris keeps blinking"));
        engine.reset();
        assert!(engine.terminal.mode_enabled(12).expect("engine reset keeps blinking"));
    }

    #[test]
    fn engine_scrolls_back_to_bottom_on_user_input() {
        let mut engine = TerminalEngine::new(20, 4).expect("engine");
        for i in 0..20 {
            engine.write_output(format!("line-{i:02}\r\n").as_bytes());
        }
        engine.scroll(ScrollCommand::Top).expect("scroll top");
        let (total, offset, len, _) = engine.scrollbar_state().expect("scrollbar");
        assert!(offset.saturating_add(len) < total);
        assert!(engine.scroll_to_bottom_on_user_input());
        let (_, bottom_offset, bottom_len, _) = engine.scrollbar_state().expect("scrollbar");
        assert_eq!(bottom_offset.saturating_add(bottom_len), total);
        assert!(!engine.scroll_to_bottom_on_user_input());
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

    fn png_fixture(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
        let mut bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut bytes, width, height);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().expect("png header");
            writer.write_image_data(rgba).expect("png image data");
        }
        bytes
    }

    fn base64_bytes(data: &[u8]) -> String {
        const TABLE: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in data.chunks(3) {
            let b0 = chunk[0];
            let b1 = chunk.get(1).copied().unwrap_or(0);
            let b2 = chunk.get(2).copied().unwrap_or(0);
            out.push(TABLE[(b0 >> 2) as usize] as char);
            out.push(TABLE[(((b0 & 3) << 4) | (b1 >> 4)) as usize] as char);
            out.push(if chunk.len() > 1 {
                TABLE[(((b1 & 15) << 2) | (b2 >> 6)) as usize] as char
            } else {
                '='
            });
            out.push(if chunk.len() > 2 { TABLE[(b2 & 63) as usize] as char } else { '=' });
        }
        out
    }

    fn kitty_png_command(image_id: u32, png: &[u8]) -> Vec<u8> {
        format!("\x1b_Ga=T,f=100,i={image_id},q=2;{}\x1b\\", base64_bytes(png)).into_bytes()
    }

    fn decode_image_frame_header(bytes: &[u8]) -> (String, u32, u64, u32, u32, u8, u32) {
        assert_eq!(bytes[0], WIRE_IMAGE_FRAME);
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
        let read_u64 = |c: &mut usize| {
            let v = u64::from_le_bytes([
                bytes[*c],
                bytes[*c + 1],
                bytes[*c + 2],
                bytes[*c + 3],
                bytes[*c + 4],
                bytes[*c + 5],
                bytes[*c + 6],
                bytes[*c + 7],
            ]);
            *c += 8;
            v
        };
        let sid_len = read_u16(&mut cursor) as usize;
        let sid = String::from_utf8(bytes[cursor..cursor + sid_len].to_vec()).expect("utf8 sid");
        cursor += sid_len;
        let image_id = read_u32(&mut cursor);
        let generation = read_u64(&mut cursor);
        let width = read_u32(&mut cursor);
        let height = read_u32(&mut cursor);
        let format = read_u8(&mut cursor);
        let pixel_len = read_u32(&mut cursor);
        let remaining = bytes.len() - cursor;
        assert_eq!(pixel_len as usize, remaining);
        (sid, image_id, generation, width, height, format, cursor as u32)
    }

    #[derive(Debug)]
    struct DecodedPlacement {
        image_id: u32,
        image_generation: u64,
        layer: u32,
        source_width: u32,
        source_height: u32,
        pixel_width: u32,
        pixel_height: u32,
        kitty_kind: u32,
    }

    fn decode_frame_images(bytes: &[u8]) -> (Vec<DecodedPlacement>, u64) {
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
        let read_u64 = |c: &mut usize| {
            let v = u64::from_le_bytes([
                bytes[*c],
                bytes[*c + 1],
                bytes[*c + 2],
                bytes[*c + 3],
                bytes[*c + 4],
                bytes[*c + 5],
                bytes[*c + 6],
                bytes[*c + 7],
            ]);
            *c += 8;
            v
        };
        let sid_len = read_u16(&mut cursor) as usize;
        cursor += sid_len;
        let flags = read_u8(&mut cursor);
        cursor += 2 + 2 + 1;
        cursor += 2 + 4 + 1 + 1;
        cursor += 3 + 3 + 3 + 1;
        if flags & 1 != 0 {
            cursor += 256 * 3;
        }
        let row_count = read_u16(&mut cursor) as usize;
        for _ in 0..row_count {
            cursor += 4 + 1 + 2 + 2;
            let cell_count = read_u16(&mut cursor) as usize;
            for _ in 0..cell_count {
                let len = read_u16(&mut cursor) as usize;
                cursor += len;
                cursor += 2 + 3 + 3;
                let underline_present = read_u8(&mut cursor);
                if underline_present != 0 {
                    cursor += 3;
                }
                cursor += 1;
            }
        }
        let image_count = read_u16(&mut cursor) as usize;
        let mut placements = Vec::with_capacity(image_count);
        for _ in 0..image_count {
            let _protocol = read_u32(&mut cursor);
            let image_id = read_u32(&mut cursor);
            let image_generation = read_u64(&mut cursor);
            let layer = read_u32(&mut cursor);
            let _z = read_u32(&mut cursor);
            let _viewport_col = read_u32(&mut cursor);
            let _viewport_row = read_u32(&mut cursor);
            let _grid_cols = read_u32(&mut cursor);
            let _grid_rows = read_u32(&mut cursor);
            let _cell_offset_x = read_u32(&mut cursor);
            let _cell_offset_y = read_u32(&mut cursor);
            let pixel_width = read_u32(&mut cursor);
            let pixel_height = read_u32(&mut cursor);
            let _source_x = read_u32(&mut cursor);
            let _source_y = read_u32(&mut cursor);
            let source_width = read_u32(&mut cursor);
            let source_height = read_u32(&mut cursor);
            let _kitty_placement_id = read_u32(&mut cursor);
            let kitty_kind = read_u32(&mut cursor);
            placements.push(DecodedPlacement {
                image_id,
                image_generation,
                layer,
                source_width,
                source_height,
                pixel_width,
                pixel_height,
                kitty_kind,
            });
        }
        let placements_generation = read_u64(&mut cursor);
        assert_eq!(cursor, bytes.len());
        (placements, placements_generation)
    }

    #[test]
    fn engine_streams_kitty_png_image_and_placement_metadata() {
        let mut engine = TerminalEngine::new(20, 4).expect("engine");
        engine.resize(20, 4, 10, 20).expect("resize");
        let pixels = [255u8, 0, 0, 255, 0, 255, 0, 128];
        let png = png_fixture(2, 1, &pixels);
        engine.write_output(&kitty_png_command(7, &png));
        let frame = engine.render_wire_frame("pty_test", true).expect("frame").expect("some");

        let image_frames = engine.take_image_frames();
        assert_eq!(image_frames.len(), 1);
        let (sid, image_id, generation, width, height, format, pixel_offset) =
            decode_image_frame_header(&image_frames[0]);
        assert_eq!(sid, "pty_test");
        assert_eq!(image_id, 7);
        assert_eq!((width, height), (2, 1));
        assert_eq!(format, 1);
        assert_eq!(&image_frames[0][pixel_offset as usize..], &pixels);
        assert!(generation > 0);

        let (placements, placements_generation) = decode_frame_images(&frame);
        assert!(placements_generation > 0);
        assert_eq!(placements.len(), 1);
        let placement = &placements[0];
        assert_eq!(placement.image_id, 7);
        assert_eq!(placement.image_generation, generation);
        assert_eq!((placement.source_width, placement.source_height), (2, 1));
        assert!(placement.pixel_width > 0 && placement.pixel_height > 0);
        assert_eq!(placement.kitty_kind, 2);
        let _ = placement.layer;

        // Same generation should not be resent on subsequent frames.
        engine.write_output(b"x");
        let frame = engine.render_wire_frame("pty_test", false).expect("frame").expect("some");
        assert!(engine.take_image_frames().is_empty());
        let (placements, _) = decode_frame_images(&frame);
        assert!(placements.iter().any(|placement| placement.image_id == 7));

        // Replacing the image bumps the generation and streams new pixels.
        let replacement_pixels = [0u8, 0, 255, 255, 10, 20, 30, 255];
        let replacement_png = png_fixture(2, 1, &replacement_pixels);
        engine.write_output(&kitty_png_command(7, &replacement_png));
        let frame = engine.render_wire_frame("pty_test", false).expect("frame").expect("some");
        let image_frames = engine.take_image_frames();
        assert_eq!(image_frames.len(), 1);
        let (_, image_id, new_generation, _, _, _, pixel_offset) =
            decode_image_frame_header(&image_frames[0]);
        assert_eq!(image_id, 7);
        assert_ne!(new_generation, generation);
        assert_eq!(&image_frames[0][pixel_offset as usize..], &replacement_pixels);
        let (placements, _) = decode_frame_images(&frame);
        let placement = placements.iter().find(|p| p.image_id == 7).expect("placement");
        assert_eq!(placement.image_generation, new_generation);
    }

    #[test]
    fn engine_ticks_kitty_animations_and_skips_hidden_sessions() {
        let mut engine = TerminalEngine::new(20, 4).expect("engine");
        engine.resize(20, 4, 10, 20).expect("resize");
        assert_eq!(engine.sync_kitty_animation_at(0, false).expect("idle"), None);

        let anim = "\x1b_Ga=T,f=32,i=2,s=1,v=1,q=2;/wAA/w==\x1b\\\
            \x1b_Ga=f,f=32,i=2,s=1,v=1,z=40,q=2;AAD//w==\x1b\\\
            \x1b_Ga=a,i=2,r=1,z=30,q=2\x1b\\\
            \x1b_Ga=a,i=2,s=3,q=2\x1b\\";
        engine.write_output(anim.as_bytes());
        let next = engine.sync_kitty_animation_at(0, false).expect("tick").expect("playing");
        assert!(next <= 40);
        let before = engine.terminal.kitty_image(2).expect("lookup").expect("image");

        assert_eq!(engine.sync_kitty_animation_at(30, true).expect("hidden"), None);
        let hidden = engine.terminal.kitty_image(2).expect("lookup").expect("image");
        assert_eq!(hidden.generation, before.generation);

        let next = engine.sync_kitty_animation_at(30, false).expect("tick").expect("playing");
        let advanced = engine.terminal.kitty_image(2).expect("lookup").expect("image");
        assert_ne!(advanced.generation, before.generation);
        assert_eq!(advanced.pixels, vec![0, 0, 255, 255]);
        assert!(next > 0);

        let frame = engine.render_wire_frame("pty_test", true).expect("frame").expect("some");
        let image_frames = engine.take_image_frames();
        assert_eq!(image_frames.len(), 1);
        let (_, image_id, generation, _, _, _, pixel_offset) =
            decode_image_frame_header(&image_frames[0]);
        assert_eq!(image_id, 2);
        assert_eq!(generation, advanced.generation);
        assert_eq!(&image_frames[0][pixel_offset as usize..], &[0, 0, 255, 255]);
        let (placements, _) = decode_frame_images(&frame);
        assert!(placements.iter().any(|p| p.image_id == 2 && p.image_generation == generation));

        engine.write_output(b"\x1b_Ga=a,i=2,s=1,q=2\x1b\\");
        assert_eq!(engine.sync_kitty_animation_at(100, false).expect("stopped"), None);
    }

    #[test]
    fn engine_treats_sixel_and_iterm2_images_as_unsupported() {
        let mut engine = TerminalEngine::new(20, 4).expect("engine");
        engine.write_output(b"before\x1bPq#0;2;100;0;0#0~-\x1b\\");
        engine.write_output(b"\x1b]1337;File=inline=1:aGVsbG8=\x07after");
        let frame = engine.render_wire_frame("pty_test", true).expect("frame").expect("some");
        let rows = decode_frame_rows(&frame);
        assert!(rows.iter().any(|(_, text)| text.contains("before")));
        assert!(rows.iter().any(|(_, text)| text.contains("after")));
        let (placements, _) = decode_frame_images(&frame);
        assert!(placements.is_empty());
        assert!(engine.take_image_frames().is_empty());
    }

    enum SinkMessage {
        Text(String),
        Binary(Vec<u8>),
    }

    struct RecordingSink(Mutex<std::sync::mpsc::Sender<SinkMessage>>);

    impl EngineOutputSink for RecordingSink {
        fn send_text(&self, text: String) {
            let _ = self.0.lock().unwrap().send(SinkMessage::Text(text));
        }

        fn send_binary(&self, bytes: Vec<u8>) {
            let _ = self.0.lock().unwrap().send(SinkMessage::Binary(bytes));
        }
    }

    fn recv_until_binary(
        rx: &std::sync::mpsc::Receiver<SinkMessage>,
    ) -> (Vec<u8>, Vec<SinkMessage>) {
        let mut seen = Vec::new();
        loop {
            let message = rx.recv_timeout(Duration::from_secs(5)).expect("sink message");
            if let SinkMessage::Binary(bytes) = &message {
                let bytes = bytes.clone();
                seen.push(message);
                return (bytes, seen);
            }
            seen.push(message);
        }
    }

    fn recv_until_json(
        rx: &std::sync::mpsc::Receiver<SinkMessage>,
        wanted: impl Fn(&Value) -> bool,
    ) -> (Value, Vec<SinkMessage>) {
        let mut seen = Vec::new();
        loop {
            let message = rx.recv_timeout(Duration::from_secs(5)).expect("sink message");
            let matched = match &message {
                SinkMessage::Text(text) => {
                    serde_json::from_str::<Value>(text).ok().filter(|value| wanted(value))
                },
                SinkMessage::Binary(_) => None,
            };
            seen.push(message);
            if let Some(value) = matched {
                return (value, seen);
            }
        }
    }

    #[test]
    fn hidden_scrollbar_and_frames_throttle_until_window_or_visible() {
        let (cmd_tx, cmd_rx) = mpsc::channel(64);
        let (pty_tx, _pty_rx) = mpsc::unbounded_channel();
        let (out_tx, out_rx) = std::sync::mpsc::channel();
        let sink = Arc::new(RecordingSink(Mutex::new(out_tx)));
        let clock = Arc::new(Mutex::new(Instant::now()));
        let clock_thread = Arc::clone(&clock);
        let t0 = *clock.lock().unwrap();
        let animation_tx = cmd_tx.downgrade();
        let thread = std::thread::spawn(move || {
            run_engine_thread_with_clock(
                "s1".into(),
                20,
                4,
                cmd_rx,
                animation_tx,
                pty_tx,
                sink,
                move || *clock_thread.lock().unwrap(),
            );
        });

        let is_kind = |kind: &'static str| {
            move |value: &Value| value.get("kind").and_then(Value::as_str) == Some(kind)
        };
        cmd_tx.try_send(EngineCommand::Output(b"hello".to_vec())).unwrap();
        let (baseline, _) = recv_until_json(&out_rx, is_kind("scrollbar"));
        let baseline_total = baseline["total"].as_u64().expect("total");
        assert_eq!(baseline["len"].as_u64(), Some(4));

        // 隐藏后 10ms（小于 200ms 窗口）写入大量输出：渲染帧与 scrollbar 都应被节流。
        *clock.lock().unwrap() = t0 + Duration::from_millis(10);
        let lines: String = (0..30).map(|index| format!("LINE_{index}\r\n")).collect();
        cmd_tx.try_send(EngineCommand::SetHidden(true)).unwrap();
        cmd_tx.try_send(EngineCommand::Output(lines.into_bytes())).unwrap();
        cmd_tx
            .try_send(EngineCommand::Search { action: SearchAction::Clear, query: None })
            .unwrap();
        let (_, first_hidden) = recv_until_json(&out_rx, is_kind("search"));
        // 第二个 Search 作为屏障：若上一轮末尾误发帧/scrollbar，会排在本回执之前。
        cmd_tx
            .try_send(EngineCommand::Search { action: SearchAction::Clear, query: None })
            .unwrap();
        let (_, second_hidden) = recv_until_json(&out_rx, is_kind("search"));
        for message in first_hidden.iter().chain(second_hidden.iter()) {
            match message {
                SinkMessage::Binary(_) => {
                    panic!("hidden session emitted a render frame inside throttle")
                },
                SinkMessage::Text(text) => {
                    if let Ok(value) = serde_json::from_str::<Value>(text) {
                        assert_ne!(
                            value.get("kind").and_then(Value::as_str),
                            Some("scrollbar"),
                            "hidden session emitted scrollbar inside throttle: {text}"
                        );
                    }
                },
            }
        }

        // 仍隐藏、时钟推进到 199ms：未满 200ms 窗口，下一批次仍不发帧与 scrollbar。
        *clock.lock().unwrap() = t0 + Duration::from_millis(199);
        cmd_tx
            .try_send(EngineCommand::Search { action: SearchAction::Clear, query: None })
            .unwrap();
        let (_, boundary_before) = recv_until_json(&out_rx, is_kind("search"));
        // 第二个 Search 作为屏障：若 199ms 批次末尾误发帧/scrollbar，会排在第二条回执之前。
        cmd_tx
            .try_send(EngineCommand::Search { action: SearchAction::Clear, query: None })
            .unwrap();
        let (_, boundary_after) = recv_until_json(&out_rx, is_kind("search"));
        for message in boundary_before.iter().chain(boundary_after.iter()) {
            match message {
                SinkMessage::Binary(_) => {
                    panic!("hidden session emitted a frame before the throttle window elapsed")
                },
                SinkMessage::Text(text) => {
                    if let Ok(value) = serde_json::from_str::<Value>(text) {
                        assert_ne!(
                            value.get("kind").and_then(Value::as_str),
                            Some("scrollbar"),
                            "hidden session emitted scrollbar before the throttle window elapsed: {text}"
                        );
                    }
                },
            }
        }

        // 仍隐藏、时钟越过 200ms 窗口后下一批次补发最新帧与最新 scrollbar。
        *clock.lock().unwrap() = t0 + Duration::from_millis(210);
        cmd_tx
            .try_send(EngineCommand::Search { action: SearchAction::Clear, query: None })
            .unwrap();
        let (window_scrollbar, window_seen) = recv_until_json(&out_rx, |value| {
            value.get("kind").and_then(Value::as_str) == Some("scrollbar")
                && value["total"].as_u64().unwrap_or(0) > baseline_total
        });
        assert!(window_scrollbar["offset"].as_u64().unwrap_or(0) > 0);
        let window_rendered: Vec<String> = window_seen
            .iter()
            .filter_map(|message| match message {
                SinkMessage::Binary(bytes) => Some(
                    decode_frame_rows(bytes)
                        .into_iter()
                        .map(|(_, text)| text)
                        .collect::<Vec<_>>()
                        .join("\n"),
                ),
                SinkMessage::Text(_) => None,
            })
            .collect();
        assert!(
            window_rendered.iter().any(|text| text.contains("LINE_29")),
            "window-expired hidden flush must render pending output: {window_rendered:?}"
        );

        // 恢复可见后立即强制补发完整帧（最新 scrollbar 已在窗口到期时发送）。
        *clock.lock().unwrap() = t0 + Duration::from_millis(250);
        cmd_tx.try_send(EngineCommand::SetHidden(false)).unwrap();
        let (visible_frame, _) = recv_until_binary(&out_rx);
        let visible_text = decode_frame_rows(&visible_frame)
            .into_iter()
            .map(|(_, text)| text)
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            visible_text.contains("LINE_29"),
            "visible frame must contain pending output: {visible_text}"
        );

        cmd_tx.try_send(EngineCommand::Shutdown).unwrap();
        drop(cmd_tx);
        thread.join().unwrap();
    }

    #[test]
    fn resize_waits_for_pty_ack_so_old_geometry_output_is_not_parsed_on_new_grid() {
        let (cmd_tx, cmd_rx) = mpsc::channel(64);
        let (pty_tx, mut pty_rx) = mpsc::unbounded_channel();
        let (out_tx, out_rx) = std::sync::mpsc::channel();
        let sink = Arc::new(RecordingSink(Mutex::new(out_tx)));
        let animation_tx = cmd_tx.downgrade();
        let thread = std::thread::spawn(move || {
            run_engine_thread("s1".into(), 20, 4, cmd_rx, animation_tx, pty_tx, sink);
        });
        let is_search = |value: &Value| value.get("kind").and_then(Value::as_str) == Some("search");

        // 进入备用屏幕并清屏（模拟 OpenCode TUI）。
        cmd_tx.try_send(EngineCommand::Output(b"\x1b[?1049h\x1b[2J\x1b[H".to_vec())).unwrap();
        cmd_tx
            .try_send(EngineCommand::Search { action: SearchAction::Clear, query: None })
            .unwrap();
        let (_, _) = recv_until_json(&out_rx, is_search);

        // 发 resize 但暂不确认：旧几何输出（写在 20 列网格的第 15 列）按旧网格解析。
        cmd_tx
            .try_send(EngineCommand::Resize { cols: 10, rows: 4, cell_width: 9, cell_height: 18 })
            .unwrap();
        cmd_tx
            .try_send(EngineCommand::Search { action: SearchAction::Clear, query: None })
            .unwrap();
        let (_, _) = recv_until_json(&out_rx, is_search);
        assert!(matches!(pty_rx.try_recv(), Ok(PtyOp::Resize { cols: 10, rows: 4 })));
        cmd_tx.try_send(EngineCommand::Output(b"\x1b[1;15HZZZ".to_vec())).unwrap();
        cmd_tx
            .try_send(EngineCommand::Search { action: SearchAction::Clear, query: None })
            .unwrap();
        let (_, _) = recv_until_json(&out_rx, is_search);
        // Search 回执先于渲染帧发出；再用一次 Search 作为屏障收取上一批渲染帧。
        cmd_tx
            .try_send(EngineCommand::Search { action: SearchAction::Clear, query: None })
            .unwrap();
        let (_, before_ack) = recv_until_json(&out_rx, is_search);
        let before_text = before_ack
            .iter()
            .rev()
            .find_map(|message| match message {
                SinkMessage::Binary(bytes) => Some(
                    decode_frame_rows(bytes)
                        .into_iter()
                        .map(|(_, text)| text)
                        .collect::<Vec<_>>()
                        .join("\n"),
                ),
                SinkMessage::Text(_) => None,
            })
            .expect("frame before resize ack");
        assert!(
            before_text.contains("ZZZ"),
            "pre-ack output must be parsed with the old 20-col grid: {before_text}"
        );

        // PTY resize 实际应用后确认：本地网格改为 10 列，旧网格第 15 列的内容被裁掉；
        // 本用例断言最终帧没有 `ZZZ` 残留（先 resize 再解析旧输出时它会落到新网格内）。
        cmd_tx.try_send(EngineCommand::ResizeApplied { cols: 10, rows: 4, error: None }).unwrap();
        cmd_tx
            .try_send(EngineCommand::Search { action: SearchAction::Clear, query: None })
            .unwrap();
        let (_, _) = recv_until_json(&out_rx, is_search);
        cmd_tx
            .try_send(EngineCommand::Search { action: SearchAction::Clear, query: None })
            .unwrap();
        let (_, after_ack) = recv_until_json(&out_rx, is_search);
        let after_text = after_ack
            .iter()
            .rev()
            .find_map(|message| match message {
                SinkMessage::Binary(bytes) => Some(
                    decode_frame_rows(bytes)
                        .into_iter()
                        .map(|(_, text)| text)
                        .collect::<Vec<_>>()
                        .join("\n"),
                ),
                SinkMessage::Text(_) => None,
            })
            .expect("frame after resize ack");
        assert!(
            !after_text.contains("ZZZ"),
            "old-geometry output beyond the new 10-col grid must be discarded, got: {after_text}"
        );

        cmd_tx.try_send(EngineCommand::Shutdown).unwrap();
        drop(cmd_tx);
        thread.join().unwrap();
    }

    #[test]
    fn synchronized_output_defers_frames_until_sync_end_or_timeout() {
        let (cmd_tx, cmd_rx) = mpsc::channel(64);
        let (pty_tx, _pty_rx) = mpsc::unbounded_channel();
        let (out_tx, out_rx) = std::sync::mpsc::channel();
        let sink = Arc::new(RecordingSink(Mutex::new(out_tx)));
        let animation_tx = cmd_tx.downgrade();
        let thread = std::thread::spawn(move || {
            run_engine_thread("s1".into(), 20, 4, cmd_rx, animation_tx, pty_tx, sink);
        });
        let is_kind = |kind: &'static str| {
            move |value: &Value| value.get("kind").and_then(Value::as_str) == Some(kind)
        };

        // 同步输出开始后、结束前：不发送中间帧（由断言校验）。
        cmd_tx.try_send(EngineCommand::Output(b"\x1b[?2026hHELLO".to_vec())).unwrap();
        cmd_tx
            .try_send(EngineCommand::Search { action: SearchAction::Clear, query: None })
            .unwrap();
        let (_, deferred) = recv_until_json(&out_rx, is_kind("search"));
        assert!(
            !deferred.iter().any(|m| matches!(m, SinkMessage::Binary(_))),
            "synchronized output emitted a frame before ?2026l"
        );

        // 结束同步输出后一次性发出完整帧。
        cmd_tx.try_send(EngineCommand::Output(b"WORLD\x1b[?2026l".to_vec())).unwrap();
        let (frame, _) = recv_until_binary(&out_rx);
        let text = decode_frame_rows(&frame)
            .into_iter()
            .map(|(_, text)| text)
            .collect::<Vec<_>>()
            .join("\n");
        assert!(text.contains("HELLOWORLD"), "final sync frame missing output: {text}");

        // 应用忘记发送 ?2026l 时，超时兜底仍应刷新画面。
        cmd_tx.try_send(EngineCommand::Output(b"\x1b[?2026hSTUCK".to_vec())).unwrap();
        let (stuck_frame, _) = recv_until_binary(&out_rx);
        let stuck_text = decode_frame_rows(&stuck_frame)
            .into_iter()
            .map(|(_, text)| text)
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            stuck_text.contains("STUCK"),
            "sync timeout fallback did not flush pending frame: {stuck_text}"
        );

        cmd_tx.try_send(EngineCommand::Shutdown).unwrap();
        drop(cmd_tx);
        thread.join().unwrap();
    }

    #[test]
    fn animation_timer_fires_once_per_delay_until_cancelled() {
        let (cmd_tx, mut cmd_rx) = mpsc::channel(8);
        let schedule = spawn_animation_timer(cmd_tx.downgrade());
        let _ = schedule.send(Some(Duration::from_millis(1)));
        assert!(matches!(cmd_rx.blocking_recv(), Some(EngineCommand::AnimationTick)));
        std::thread::sleep(Duration::from_millis(30));
        assert!(cmd_rx.try_recv().is_err());
        let _ = schedule.send(None);
        let _ = schedule.send(Some(Duration::from_millis(1)));
        assert!(matches!(cmd_rx.blocking_recv(), Some(EngineCommand::AnimationTick)));
        drop(schedule);
        drop(cmd_tx);
    }

    #[test]
    fn animation_timer_does_not_keep_engine_queue_open() {
        let (cmd_tx, mut cmd_rx) = mpsc::channel(8);
        let schedule = spawn_animation_timer(cmd_tx.downgrade());
        drop(cmd_tx);
        let _ = schedule.send(Some(Duration::from_millis(1)));
        assert!(cmd_rx.blocking_recv().is_none());
    }

    #[test]
    fn emits_mouse_shape_control_event_from_osc22() {
        let (cmd_tx, cmd_rx) = mpsc::channel(64);
        let (pty_tx, _pty_rx) = mpsc::unbounded_channel();
        let (out_tx, out_rx) = std::sync::mpsc::channel();
        let sink = Arc::new(RecordingSink(Mutex::new(out_tx)));
        let animation_tx = cmd_tx.downgrade();
        let thread = std::thread::spawn(move || {
            run_engine_thread("s1".into(), 20, 4, cmd_rx, animation_tx, pty_tx, sink);
        });
        let is_shape = |shape: &'static str| {
            move |value: &Value| {
                value.get("kind").and_then(Value::as_str) == Some("mouseShape")
                    && value.get("shape").and_then(Value::as_str) == Some(shape)
            }
        };

        cmd_tx.try_send(EngineCommand::Output(b"\x1b]22;default\x1b\\".to_vec())).unwrap();
        cmd_tx
            .try_send(EngineCommand::Search { action: SearchAction::Clear, query: None })
            .unwrap();
        let (event, _) = recv_until_json(&out_rx, is_shape("default"));
        assert_eq!(event["sessionId"], "s1");

        cmd_tx.try_send(EngineCommand::Output(b"\x1b]22;pointer\x07".to_vec())).unwrap();
        cmd_tx
            .try_send(EngineCommand::Search { action: SearchAction::Clear, query: None })
            .unwrap();
        let (event, _) = recv_until_json(&out_rx, is_shape("pointer"));
        assert_eq!(event["sessionId"], "s1");

        cmd_tx.try_send(EngineCommand::Shutdown).unwrap();
        drop(cmd_tx);
        thread.join().unwrap();
    }

    fn saw_mouse_tracking_scrollbar(messages: &[SinkMessage]) -> bool {
        messages.iter().any(|message| match message {
            SinkMessage::Text(text) => serde_json::from_str::<Value>(text).is_ok_and(|value| {
                value.get("kind").and_then(Value::as_str) == Some("scrollbar")
                    && value.get("mouseTracking").and_then(Value::as_bool) == Some(true)
            }),
            SinkMessage::Binary(_) => false,
        })
    }

    fn saw_mouse_shape(messages: &[SinkMessage], expected: &str) -> bool {
        messages.iter().any(|message| match message {
            SinkMessage::Text(text) => serde_json::from_str::<Value>(text).is_ok_and(|value| {
                value.get("kind").and_then(Value::as_str) == Some("mouseShape")
                    && value.get("shape").and_then(Value::as_str) == Some(expected)
            }),
            SinkMessage::Binary(_) => false,
        })
    }

    fn saw_any_mouse_shape(messages: &[SinkMessage]) -> bool {
        messages.iter().any(|message| match message {
            SinkMessage::Text(text) => serde_json::from_str::<Value>(text)
                .is_ok_and(|value| value.get("kind").and_then(Value::as_str) == Some("mouseShape")),
            SinkMessage::Binary(_) => false,
        })
    }

    #[test]
    fn replays_control_state_when_view_becomes_visible() {
        let (cmd_tx, cmd_rx) = mpsc::channel(64);
        let (pty_tx, _pty_rx) = mpsc::unbounded_channel();
        let (out_tx, out_rx) = std::sync::mpsc::channel();
        let sink = Arc::new(RecordingSink(Mutex::new(out_tx)));
        let animation_tx = cmd_tx.downgrade();
        let thread = std::thread::spawn(move || {
            run_engine_thread("s1".into(), 20, 4, cmd_rx, animation_tx, pty_tx, sink);
        });
        let is_search = |value: &Value| value.get("kind").and_then(Value::as_str) == Some("search");

        // OpenCode/OpenTUI 真实启动控制序列：开启 mouseTracking，并通过 OSC 22 请求 default 指针。
        cmd_tx
            .try_send(EngineCommand::Output(
                b"\x1b[?1000h\x1b[?1002h\x1b[?1003h\x1b[?1006h\x1b]22;default\x1b\\".to_vec(),
            ))
            .unwrap();
        cmd_tx
            .try_send(EngineCommand::Search { action: SearchAction::Clear, query: None })
            .unwrap();
        let (_, first) = recv_until_json(&out_rx, is_search);
        cmd_tx
            .try_send(EngineCommand::Search { action: SearchAction::Clear, query: None })
            .unwrap();
        let (_, initial) = recv_until_json(&out_rx, is_search);
        assert!(
            saw_mouse_tracking_scrollbar(&first) || saw_mouse_tracking_scrollbar(&initial),
            "initial control events must include mouseTracking=true"
        );
        assert!(
            saw_mouse_shape(&first, "default") || saw_mouse_shape(&initial, "default"),
            "initial control events must include OSC 22 default mouse shape"
        );

        // 模拟切换中心标签后 TerminalView 重新挂载：本用例断言重新可见时会重放当前
        // 控制状态；缺失时新视图将保持 mouseTracking=false / mouseShape=null，回退成 I-beam。
        cmd_tx.try_send(EngineCommand::SetHidden(false)).unwrap();
        let (_, frame) = recv_until_binary(&out_rx);
        cmd_tx
            .try_send(EngineCommand::Search { action: SearchAction::Clear, query: None })
            .unwrap();
        let (_, trailing) = recv_until_json(&out_rx, is_search);
        let mut replay = frame;
        replay.extend(trailing);
        assert!(
            saw_mouse_tracking_scrollbar(&replay),
            "visible replay must include current scrollbar mouseTracking state"
        );
        assert!(
            saw_mouse_shape(&replay, "default"),
            "visible replay must include current OSC 22 mouse shape"
        );

        cmd_tx.try_send(EngineCommand::Shutdown).unwrap();
        drop(cmd_tx);
        thread.join().unwrap();
    }

    #[test]
    fn visible_replay_does_not_announce_implicit_text_mouse_shape() {
        let (cmd_tx, cmd_rx) = mpsc::channel(64);
        let (pty_tx, _pty_rx) = mpsc::unbounded_channel();
        let (out_tx, out_rx) = std::sync::mpsc::channel();
        let sink = Arc::new(RecordingSink(Mutex::new(out_tx)));
        let animation_tx = cmd_tx.downgrade();
        let thread = std::thread::spawn(move || {
            run_engine_thread("s1".into(), 20, 4, cmd_rx, animation_tx, pty_tx, sink);
        });
        let is_search = |value: &Value| value.get("kind").and_then(Value::as_str) == Some("search");

        // 普通 shell 未发 OSC 22：libghostty 初始 mouse_shape=Text 不是应用请求，
        // 不能在重新可见时当成 mouseShape=text 重放，否则会污染后续 mouseTracking。
        cmd_tx.try_send(EngineCommand::Output(b"hello".to_vec())).unwrap();
        cmd_tx
            .try_send(EngineCommand::Search { action: SearchAction::Clear, query: None })
            .unwrap();
        let (_, first) = recv_until_json(&out_rx, is_search);
        cmd_tx
            .try_send(EngineCommand::Search { action: SearchAction::Clear, query: None })
            .unwrap();
        let (_, initial) = recv_until_json(&out_rx, is_search);
        assert!(!saw_any_mouse_shape(&first) && !saw_any_mouse_shape(&initial));

        cmd_tx.try_send(EngineCommand::SetHidden(false)).unwrap();
        let (_, frame) = recv_until_binary(&out_rx);
        cmd_tx
            .try_send(EngineCommand::Search { action: SearchAction::Clear, query: None })
            .unwrap();
        let (_, trailing) = recv_until_json(&out_rx, is_search);
        let mut replay = frame;
        replay.extend(trailing);
        assert!(
            !saw_any_mouse_shape(&replay),
            "implicit Text shape must not be replayed as an OSC 22 request"
        );

        cmd_tx.try_send(EngineCommand::Shutdown).unwrap();
        drop(cmd_tx);
        thread.join().unwrap();
    }

    #[test]
    fn engine_enables_mouse_tracking_encoder_options() {
        let mut engine = TerminalEngine::new(20, 4).expect("engine");
        engine.write_output(b"\x1b[?1003h\x1b[?1006h");
        let geometry = MouseGeometryInput {
            screen_width: 800.0,
            screen_height: 600.0,
            cell_width: 10.0,
            cell_height: 20.0,
            padding_top: 0.0,
            padding_bottom: 0.0,
            padding_left: 0.0,
            padding_right: 0.0,
        };
        let motion = |x: f32, y: f32, button: Option<MouseButton>| MouseInput {
            action: MouseAction::Motion,
            button,
            mods: 0,
            x,
            y,
            geometry: Some(geometry),
        };
        let press = MouseInput {
            action: MouseAction::Press,
            button: Some(MouseButton::Left),
            mods: 0,
            x: 15.0,
            y: 25.0,
            geometry: Some(geometry),
        };
        let release = MouseInput {
            action: MouseAction::Release,
            button: Some(MouseButton::Left),
            mods: 0,
            x: 15.0,
            y: 25.0,
            geometry: Some(geometry),
        };
        let _ = engine.encode_mouse(&press).expect("press");
        assert!(
            !engine
                .encode_mouse(&motion(45.0, 25.0, Some(MouseButton::Left)))
                .expect("new cell motion")
                .is_empty(),
            "dragging into a new cell should report motion"
        );
        assert!(
            engine
                .encode_mouse(&motion(46.0, 26.0, Some(MouseButton::Left)))
                .expect("same cell motion")
                .is_empty(),
            "motion in the same cell should be skipped when track_last_cell is enabled"
        );
        assert!(
            !engine
                .encode_mouse(&motion(900.0, 700.0, Some(MouseButton::Left)))
                .expect("outside motion")
                .is_empty(),
            "motion outside the viewport must still be reported while a button is pressed"
        );
        // 回到不同单元格后释放：按钮计数归零，随后无权按钮的视口外 motion 不再上报。
        let _ = engine
            .encode_mouse(&motion(45.0, 25.0, Some(MouseButton::Left)))
            .expect("inside reset");
        let _ = engine.encode_mouse(&release).expect("release");
        assert!(
            engine
                .encode_mouse(&motion(900.0, 700.0, None))
                .expect("outside motion after release")
                .is_empty(),
            "released button must clear any_button_pressed"
        );
    }

    #[test]
    fn engine_encodes_cell_mouse_with_scaled_fractional_geometry() {
        let mut engine = TerminalEngine::new(20, 4).expect("engine");
        engine.write_output(b"\x1b[?1003h\x1b[?1006h");
        let geometry = MouseGeometryInput {
            screen_width: 400.5,
            screen_height: 300.25,
            cell_width: 7.6171875,
            cell_height: 15.0,
            padding_top: 0.0,
            padding_bottom: 0.0,
            padding_left: 0.0,
            padding_right: 0.0,
        };
        let press = MouseInput {
            action: MouseAction::Press,
            button: Some(MouseButton::Left),
            mods: 0,
            x: 7.8,
            y: 1.0,
            geometry: Some(geometry),
        };
        let bytes = engine.encode_mouse(&press).expect("cell mouse encode");
        assert_eq!(String::from_utf8(bytes).unwrap(), "\x1b[<0;2;1M");
    }

    #[test]
    fn engine_encodes_sgr_pixels_with_unscaled_coordinates() {
        let mut engine = TerminalEngine::new(20, 4).expect("engine");
        engine.write_output(b"\x1b[?1003h\x1b[?1016h");
        let geometry = MouseGeometryInput {
            screen_width: 800.5,
            screen_height: 600.25,
            cell_width: 7.6171875,
            cell_height: 15.0,
            padding_top: 0.0,
            padding_bottom: 0.0,
            padding_left: 1.0,
            padding_right: 0.0,
        };
        let press = MouseInput {
            action: MouseAction::Press,
            button: Some(MouseButton::Left),
            mods: 0,
            x: 15.3,
            y: 25.5,
            geometry: Some(geometry),
        };
        let bytes = engine.encode_mouse(&press).expect("sgr pixels encode");
        assert_eq!(String::from_utf8(bytes).unwrap(), "\x1b[<0;14;26M");
    }

    #[test]
    fn refresh_search_viewport_returns_matches_for_new_viewport() {
        let mut engine = TerminalEngine::new(20, 4).expect("engine");
        let mut lines = String::new();
        for i in 0..30 {
            lines.push_str(&format!("alpha line {i}\r\n"));
        }
        engine.write_output(lines.as_bytes());
        engine.search_query = Some("alpha".into());
        engine.search_index = Some(0);
        let response = engine.refresh_search_viewport("pty_test").expect("search response");
        assert_eq!(response["kind"], "search");
        assert_eq!(response["total"], 30);
        let visible = response["matches"].as_array().expect("matches").len();
        assert!(visible > 0 && visible < 30, "viewport matches should be filtered: {response}");
        // 滚动到顶部后刷新应返回顶部行的匹配坐标。
        engine.scroll(ScrollCommand::Top).expect("scroll top");
        let top = engine.refresh_search_viewport("pty_test").expect("search response");
        let matches = top["matches"].as_array().expect("matches");
        assert!(!matches.is_empty());
        assert_eq!(matches[0]["start"]["y"], 0);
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
