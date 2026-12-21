use crate::state::ServerState;
use crate::terminal_engine::{
    EngineCommand, EngineOutputSink, KeyInput, MouseInput, ScrollCommand, SearchAction,
    SelectionAction, key_from_name, parse_mods,
};
use adl_ghostty_vt::{KeyAction, MouseAction, MouseButton, MouseGeometry, Rgb, Win32Key};
use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::response::IntoResponse;
use futures::{SinkExt, StreamExt};
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;

/// 出站帧容量（有界 = 背压）。
///
/// 合批后单会话约 ≤125 帧/秒（8 ms 一批），256 帧≈2 秒缓冲。队列满时
/// 引擎线程/PTY 读取会被阻塞，OS 管道写满后子进程自己变慢，而不是把内存堆成无界队列。
const OUTBOUND_CAPACITY: usize = 256;
/// 单批发送超时：客户端半死（TCP 不 RST）时避免发送任务永久挂起。
const SEND_TIMEOUT: Duration = Duration::from_secs(5);

pub async fn ws_handler(
    State(state): State<ServerState>,
    ws: WebSocketUpgrade,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_socket(state, socket))
}

struct WsFrameSink {
    tx: mpsc::Sender<Message>,
}

impl EngineOutputSink for WsFrameSink {
    fn send_text(&self, text: String) {
        if self.tx.blocking_send(Message::Text(text)).is_err() {
            tracing::debug!("pty_ws: outbound queue closed, text frame dropped");
        }
    }

    fn send_binary(&self, bytes: Vec<u8>) {
        if self.tx.blocking_send(Message::Binary(bytes)).is_err() {
            tracing::debug!("pty_ws: outbound queue closed, binary frame dropped");
        }
    }
}

struct DispatchOutcome {
    reply: Option<Message>,
    created: Option<String>,
    start: Option<String>,
}

impl DispatchOutcome {
    fn none() -> Self {
        Self { reply: None, created: None, start: None }
    }
    fn error(sid: Option<&str>, message: &str) -> Self {
        Self { reply: Some(error_message(sid, message)), created: None, start: None }
    }
}

async fn handle_socket(state: ServerState, socket: WebSocket) {
    let (tx, mut rx) = mpsc::channel::<Message>(OUTBOUND_CAPACITY);
    let sink: Arc<dyn EngineOutputSink> = Arc::new(WsFrameSink { tx: tx.clone() });
    let (mut sink_ws, mut stream) = socket.split();
    let mut created: Vec<String> = Vec::new();

    // 发送任务：先把队列里已就绪的帧 `feed` 完再一次 `flush`，每批只建一个超时定时器。
    let mut sender_task = tokio::spawn(async move {
        tracing::trace!("pty_ws sender: task started");
        while let Some(first) = rx.recv().await {
            let mut batch = vec![first];
            while let Ok(next) = rx.try_recv() {
                batch.push(next);
            }
            let frames = batch.len();
            let send_batch = async {
                for msg in batch {
                    sink_ws.feed(msg).await?;
                }
                sink_ws.flush().await
            };
            match tokio::time::timeout(SEND_TIMEOUT, send_batch).await {
                Ok(Ok(())) => tracing::trace!(frames, "pty_ws sender: batch sent"),
                Ok(Err(e)) => {
                    tracing::warn!(error = %e, "pty_ws sender: failed to send");
                    break;
                },
                Err(_) => {
                    tracing::warn!(frames, "pty_ws sender: send timed out, closing connection");
                    break;
                },
            }
        }
        tracing::trace!("pty_ws sender: task ended");
    });

    loop {
        tokio::select! {
            incoming = stream.next() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        tracing::trace!(text = %text, "pty_ws: received text frame");
                        let outcome = dispatch_frame(&state, &sink, &text).await;
                        if let Some(sid) = outcome.created {
                            created.push(sid.clone());
                        }
                        if let Some(reply) = outcome.reply {
                            if tx.send(reply).await.is_err() {
                                tracing::warn!("pty_ws: failed to queue reply");
                                break;
                            }
                        }
                        if let Some(sid) = outcome.start {
                            if let Err(error) = state.terminal_engines.start(&sid) {
                                let frame = error_message(Some(&sid), &error.to_string());
                                if tx.send(frame).await.is_err() {
                                    break;
                                }
                            }
                        }
                    },
                    Some(Ok(Message::Close(_))) => {
                        tracing::debug!("pty_ws: received close frame");
                        break;
                    },
                    Some(Err(e)) => {
                        tracing::error!(error = %e, "pty_ws: received error");
                        break;
                    },
                    None => {
                        tracing::debug!("pty_ws: stream ended");
                        break;
                    },
                    Some(Ok(Message::Binary(_)))
                    | Some(Ok(Message::Ping(_)))
                    | Some(Ok(Message::Pong(_))) => {},
                }
            }
            ended = &mut sender_task => {
                tracing::warn!(result = ?ended, "pty_ws: sender task ended, closing connection");
                break;
            }
        }
    }

    for sid in &created {
        let _ = state.terminal_engines.kill(sid).await;
    }
    drop(sink);
    drop(tx);
    if !sender_task.is_finished() {
        let _ = tokio::time::timeout(SEND_TIMEOUT, &mut sender_task).await;
    }
}

async fn dispatch_frame(
    state: &ServerState,
    sink: &Arc<dyn EngineOutputSink>,
    text: &str,
) -> DispatchOutcome {
    let value: Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(_) => return DispatchOutcome::error(None, "invalid JSON frame"),
    };
    let Some(kind) = value.get("kind").and_then(|k| k.as_str()) else {
        return DispatchOutcome::error(None, "frame missing 'kind'");
    };

    match kind {
        "ping" => DispatchOutcome {
            reply: Some(Message::Text(serde_json::json!({"kind": "pong"}).to_string())),
            created: None,
            start: None,
        },
        "create" => {
            let shell = value
                .get("shell")
                .and_then(|s| s.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("powershell");
            let cwd = value
                .get("cwd")
                .and_then(|s| s.as_str())
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned)
                .unwrap_or_else(default_terminal_cwd);
            let cwd = if std::path::Path::new(&cwd).is_dir() {
                cwd
            } else {
                let fallback = default_terminal_cwd();
                tracing::warn!(
                    requested = %cwd,
                    fallback = %fallback,
                    "pty_ws: requested cwd does not exist, falling back to default"
                );
                fallback
            };
            let cols = value
                .get("cols")
                .and_then(|c| c.as_u64())
                .and_then(|c| u16::try_from(c).ok())
                .unwrap_or(80);
            let rows = value
                .get("rows")
                .and_then(|c| c.as_u64())
                .and_then(|c| u16::try_from(c).ok())
                .unwrap_or(24);

            tracing::info!(
                shell = %shell,
                cwd = %cwd,
                cols = cols,
                rows = rows,
                "pty_ws: received create request"
            );

            match state.terminal_engines.create(sink.clone(), shell, &cwd, cols, rows).await {
                Ok(sid) => DispatchOutcome {
                    reply: Some(Message::Text(
                        serde_json::json!({"kind": "created", "sessionId": sid, "cols": cols, "rows": rows})
                            .to_string(),
                    )),
                    created: Some(sid.clone()),
                    start: Some(sid),
                },
                Err(e) => {
                    tracing::error!(error = %e, "pty_ws: session creation failed");
                    DispatchOutcome::error(None, &e.to_string())
                },
            }
        },
        "input" | "text" => {
            let Some(sid) = session_id(&value) else {
                return DispatchOutcome::error(None, "input frame missing sessionId");
            };
            let data = match kind {
                "input" => value.get("data").and_then(|d| d.as_str()).unwrap_or(""),
                _ => value.get("text").and_then(|d| d.as_str()).unwrap_or(""),
            };
            send_command(state, sid, EngineCommand::Text(data.to_string())).await
        },
        "key" => {
            let Some(sid) = session_id(&value) else {
                return DispatchOutcome::error(None, "key frame missing sessionId");
            };
            match parse_key_input(&value) {
                Ok(input) => send_command(state, sid, EngineCommand::Key(input)).await,
                Err(message) => DispatchOutcome::error(Some(sid), &message),
            }
        },
        "mouse" => {
            let Some(sid) = session_id(&value) else {
                return DispatchOutcome::error(None, "mouse frame missing sessionId");
            };
            match parse_mouse_input(&value) {
                Ok(input) => send_command(state, sid, EngineCommand::Mouse(input)).await,
                Err(message) => DispatchOutcome::error(Some(sid), &message),
            }
        },
        "focus" => {
            let Some(sid) = session_id(&value) else {
                return DispatchOutcome::error(None, "focus frame missing sessionId");
            };
            let gained = value.get("gained").and_then(|g| g.as_bool()).unwrap_or(false);
            send_command(state, sid, EngineCommand::Focus(gained)).await
        },
        "paste" => {
            let Some(sid) = session_id(&value) else {
                return DispatchOutcome::error(None, "paste frame missing sessionId");
            };
            let text = value.get("text").and_then(|t| t.as_str()).unwrap_or("");
            let bracketed = value.get("bracketed").and_then(|b| b.as_bool()).unwrap_or(false);
            send_command(state, sid, EngineCommand::Paste { text: text.to_string(), bracketed })
                .await
        },
        "resize" => {
            let Some(sid) = session_id(&value) else {
                return DispatchOutcome::error(None, "resize frame missing sessionId");
            };
            let cols = value
                .get("cols")
                .and_then(|c| c.as_u64())
                .and_then(|c| u16::try_from(c).ok())
                .unwrap_or(80);
            let rows = value
                .get("rows")
                .and_then(|c| c.as_u64())
                .and_then(|c| u16::try_from(c).ok())
                .unwrap_or(24);
            let cell_width = value
                .get("cellWidth")
                .and_then(|c| c.as_u64())
                .and_then(|c| u32::try_from(c).ok())
                .unwrap_or(8);
            let cell_height = value
                .get("cellHeight")
                .and_then(|c| c.as_u64())
                .and_then(|c| u32::try_from(c).ok())
                .unwrap_or(16);
            send_command(state, sid, EngineCommand::Resize { cols, rows, cell_width, cell_height })
                .await
        },
        "theme" => {
            let Some(sid) = session_id(&value) else {
                return DispatchOutcome::error(None, "theme frame missing sessionId");
            };
            let foreground = parse_optional_rgb(value.get("foreground"), "foreground");
            let background = parse_optional_rgb(value.get("background"), "background");
            let cursor = parse_optional_rgb(value.get("cursor"), "cursor");
            let (foreground, background, cursor) = match (foreground, background, cursor) {
                (Ok(f), Ok(b), Ok(c)) => (f, b, c),
                (Err(m), _, _) | (_, Err(m), _) | (_, _, Err(m)) => {
                    return DispatchOutcome::error(Some(sid), &m);
                },
            };
            let palette = match value.get("palette") {
                None | Some(Value::Null) => None,
                Some(raw) => match parse_palette(raw) {
                    Ok(colors) => Some(colors),
                    Err(message) => return DispatchOutcome::error(Some(sid), &message),
                },
            };
            send_command(
                state,
                sid,
                EngineCommand::SetTheme { foreground, background, cursor, palette },
            )
            .await
        },
        "search" => {
            let Some(sid) = session_id(&value) else {
                return DispatchOutcome::error(None, "search frame missing sessionId");
            };
            let query = value.get("query").and_then(|q| q.as_str()).unwrap_or("");
            let (action, payload) = if query.is_empty() {
                (SearchAction::Clear, None)
            } else {
                (SearchAction::Set, Some(query.to_string()))
            };
            send_command(state, sid, EngineCommand::Search { action, query: payload }).await
        },
        "searchNext" | "searchPrev" | "searchClear" => {
            let Some(sid) = session_id(&value) else {
                return DispatchOutcome::error(None, "search frame missing sessionId");
            };
            let action = match kind {
                "searchNext" => SearchAction::Next,
                "searchPrev" => SearchAction::Prev,
                _ => SearchAction::Clear,
            };
            send_command(state, sid, EngineCommand::Search { action, query: None }).await
        },
        "selection" => {
            let Some(sid) = session_id(&value) else {
                return DispatchOutcome::error(None, "selection frame missing sessionId");
            };
            let action = match value.get("action").and_then(|a| a.as_str()) {
                Some("all") => SelectionAction::All,
                Some("clear") => SelectionAction::Clear,
                other => {
                    return DispatchOutcome::error(
                        Some(sid),
                        &format!("unsupported selection action: {}", other.unwrap_or("missing")),
                    );
                },
            };
            send_command(state, sid, EngineCommand::Selection(action)).await
        },
        "scroll" => {
            let Some(sid) = session_id(&value) else {
                return DispatchOutcome::error(None, "scroll frame missing sessionId");
            };
            let command = match value.get("action").and_then(|a| a.as_str()).unwrap_or("delta") {
                "top" => ScrollCommand::Top,
                "bottom" => ScrollCommand::Bottom,
                "row" => {
                    let row = value.get("row").and_then(|r| r.as_u64()).unwrap_or(0);
                    ScrollCommand::Row(row)
                },
                "delta" => {
                    let delta = value
                        .get("delta")
                        .and_then(|d| d.as_i64())
                        .unwrap_or(0)
                        .clamp(i32::MIN as i64, i32::MAX as i64)
                        as i32;
                    ScrollCommand::Delta(delta)
                },
                other => {
                    return DispatchOutcome::error(
                        Some(sid),
                        &format!("unsupported scroll action: {other}"),
                    );
                },
            };
            send_command(state, sid, EngineCommand::Scroll(command)).await
        },
        "visibility" => {
            let Some(sid) = session_id(&value) else {
                return DispatchOutcome::error(None, "visibility frame missing sessionId");
            };
            let hidden = value.get("hidden").and_then(|h| h.as_bool()).unwrap_or(false);
            send_command(state, sid, EngineCommand::SetHidden(hidden)).await
        },
        "forceFrame" => {
            let Some(sid) = session_id(&value) else {
                return DispatchOutcome::error(None, "forceFrame frame missing sessionId");
            };
            send_command(state, sid, EngineCommand::ForceFrame).await
        },
        "reset" => {
            let Some(sid) = session_id(&value) else {
                return DispatchOutcome::error(None, "reset frame missing sessionId");
            };
            send_command(state, sid, EngineCommand::Reset).await
        },
        "rekey" => {
            let Some(sid) = session_id(&value) else {
                return DispatchOutcome::error(None, "rekey frame missing sessionId");
            };
            send_command(state, sid, EngineCommand::Rekey).await
        },
        "kill" => {
            let Some(sid) = session_id(&value) else {
                return DispatchOutcome::error(None, "kill frame missing sessionId");
            };
            match state.terminal_engines.kill(sid).await {
                Ok(()) => DispatchOutcome::none(),
                Err(e) => DispatchOutcome::error(Some(sid), &e.to_string()),
            }
        },
        _ => DispatchOutcome::error(None, &format!("unknown frame kind: {kind}")),
    }
}

async fn send_command(state: &ServerState, sid: &str, command: EngineCommand) -> DispatchOutcome {
    match state.terminal_engines.send(sid, command).await {
        Ok(()) => DispatchOutcome::none(),
        Err(e) => {
            tracing::warn!(session_id = %sid, error = %e, "pty_ws: command failed");
            DispatchOutcome::error(Some(sid), &e.to_string())
        },
    }
}

fn session_id(value: &Value) -> Option<&str> {
    value.get("sessionId").and_then(|s| s.as_str()).filter(|s| !s.is_empty())
}

fn parse_key_input(value: &Value) -> Result<KeyInput, String> {
    let key = match value.get("key") {
        Some(Value::Number(number)) => number
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .ok_or_else(|| "key number is out of range".to_string())?,
        Some(Value::String(name)) => {
            key_from_name(name).ok_or_else(|| format!("unsupported key name: {name}"))?
        },
        _ => return Err("key frame missing 'key'".into()),
    };
    let action = match value.get("action").and_then(|a| a.as_str()).unwrap_or("press") {
        "press" | "down" => KeyAction::Press,
        "release" | "up" => KeyAction::Release,
        "repeat" => KeyAction::Repeat,
        other => return Err(format!("unsupported key action: {other}")),
    };
    let mods = parse_mods(value.get("mods"));
    let utf8 = value
        .get("text")
        .or_else(|| value.get("utf8"))
        .and_then(|t| t.as_str())
        .map(ToOwned::to_owned);
    let unshifted = value.get("unshiftedCodepoint").and_then(|c| c.as_u64()).map(|c| c as u32);
    let composing = value.get("composing").and_then(|c| c.as_bool()).unwrap_or(false);
    let win32 = value.get("win32").and_then(|raw| {
        Some(Win32Key {
            virtual_key: raw.get("virtualKey")?.as_u64()? as u16,
            scan_code: raw.get("scanCode")?.as_u64()? as u16,
            extended: raw.get("extended").and_then(|e| e.as_bool()).unwrap_or(false),
            has_unicode_char: raw.get("hasUnicodeChar").and_then(|e| e.as_bool()).unwrap_or(false),
            unicode_char: raw.get("unicodeChar").and_then(|e| e.as_u64()).unwrap_or(0) as u16,
        })
    });
    Ok(KeyInput { key, action, mods, utf8, unshifted, composing, win32 })
}

fn parse_mouse_input(value: &Value) -> Result<MouseInput, String> {
    let action = match value.get("action").and_then(|a| a.as_str()).unwrap_or("press") {
        "press" => MouseAction::Press,
        "release" => MouseAction::Release,
        "motion" | "move" => MouseAction::Motion,
        other => return Err(format!("unsupported mouse action: {other}")),
    };
    let button = match value.get("button").and_then(|b| b.as_str()) {
        None => None,
        Some(name) => Some(match name.to_ascii_lowercase().as_str() {
            "left" => MouseButton::Left,
            "right" => MouseButton::Right,
            "middle" => MouseButton::Middle,
            "four" => MouseButton::Four,
            "five" => MouseButton::Five,
            "six" => MouseButton::Six,
            "seven" => MouseButton::Seven,
            "eight" => MouseButton::Eight,
            "nine" => MouseButton::Nine,
            "ten" => MouseButton::Ten,
            "eleven" => MouseButton::Eleven,
            other => return Err(format!("unsupported mouse button: {other}")),
        }),
    };
    let mods = parse_mods(value.get("mods"));
    let x = value.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
    let y = value.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
    let geometry = value.get("geometry").and_then(|g| {
        Some(MouseGeometry {
            screen_width: g.get("screenWidth")?.as_u64()? as u32,
            screen_height: g.get("screenHeight")?.as_u64()? as u32,
            cell_width: g.get("cellWidth")?.as_u64()? as u32,
            cell_height: g.get("cellHeight")?.as_u64()? as u32,
            padding_top: g.get("paddingTop").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
            padding_bottom: g.get("paddingBottom").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
            padding_left: g.get("paddingLeft").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
            padding_right: g.get("paddingRight").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
        })
    });
    Ok(MouseInput { action, button, mods, x, y, geometry })
}

fn parse_optional_rgb(value: Option<&Value>, field: &str) -> Result<Option<Rgb>, String> {
    let Some(value) = value else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    parse_rgb(value, field).map(Some)
}

fn parse_rgb(value: &Value, field: &str) -> Result<Rgb, String> {
    if let Some(array) = value.as_array() {
        if array.len() != 3 {
            return Err(format!("{field} must be [r, g, b]"));
        }
        let r = array[0].as_u64().ok_or_else(|| format!("{field} r invalid"))?;
        let g = array[1].as_u64().ok_or_else(|| format!("{field} g invalid"))?;
        let b = array[2].as_u64().ok_or_else(|| format!("{field} b invalid"))?;
        return Ok(Rgb {
            r: u8::try_from(r).map_err(|_| format!("{field} r out of range"))?,
            g: u8::try_from(g).map_err(|_| format!("{field} g out of range"))?,
            b: u8::try_from(b).map_err(|_| format!("{field} b out of range"))?,
        });
    }
    if let Some(object) = value.as_object() {
        let r =
            object.get("r").and_then(|v| v.as_u64()).ok_or_else(|| format!("{field} r invalid"))?;
        let g =
            object.get("g").and_then(|v| v.as_u64()).ok_or_else(|| format!("{field} g invalid"))?;
        let b =
            object.get("b").and_then(|v| v.as_u64()).ok_or_else(|| format!("{field} b invalid"))?;
        return Ok(Rgb {
            r: u8::try_from(r).map_err(|_| format!("{field} r out of range"))?,
            g: u8::try_from(g).map_err(|_| format!("{field} g out of range"))?,
            b: u8::try_from(b).map_err(|_| format!("{field} b out of range"))?,
        });
    }
    Err(format!("{field} must be [r, g, b] or {{r,g,b}}"))
}

fn parse_palette(value: &Value) -> Result<Vec<Rgb>, String> {
    let Some(array) = value.as_array() else {
        return Err("palette must be an array of 256 colors".into());
    };
    if array.len() != 256 {
        return Err(format!("palette must have 256 entries, got {}", array.len()));
    }
    let mut colors = Vec::with_capacity(256);
    for (index, entry) in array.iter().enumerate() {
        colors.push(parse_rgb(entry, &format!("palette[{index}]"))?);
    }
    Ok(colors)
}

fn error_message(sid: Option<&str>, message: &str) -> Message {
    let mut frame = serde_json::json!({ "kind": "error", "message": message });
    if let Some(sid) = sid {
        frame["sessionId"] = Value::String(sid.to_string());
    }
    Message::Text(frame.to_string())
}

/// 未指定 cwd 时解析用户主目录（Windows `USERPROFILE` / Unix `HOME`），
/// 供"默认终端目录"等独立终端使用，避免跟随服务进程的当前目录。
fn default_terminal_cwd() -> String {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .or_else(|| std::env::current_dir().ok().map(|p| p.into_os_string()))
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| ".".to_string())
}
