use crate::state::ServerState;
use adl_pty::PtyEventEmitter;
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
/// `emit_output` 会等待 → 读 PTY 的循环暂停 → OS 管道写满后子进程自己变慢，
/// 而不是把内存堆成无界队列（旧实现的 `unbounded_channel` 正是内存与延迟双失控的来源）。
const OUTBOUND_CAPACITY: usize = 256;
/// 单批发送超时：客户端半死（TCP 不 RST）时避免发送任务永久挂起。
const SEND_TIMEOUT: Duration = Duration::from_secs(5);

pub async fn ws_handler(
    State(state): State<ServerState>,
    ws: WebSocketUpgrade,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_socket(state, socket))
}

struct WsEmitter {
    tx: mpsc::Sender<Message>,
}

#[async_trait::async_trait]
impl PtyEventEmitter for WsEmitter {
    async fn emit_output(&self, session_id: &str, data: &str) {
        let frame = serde_json::json!({
            "kind": "output",
            "sessionId": session_id,
            "data": data
        });
        // 有界队列：满则等待（背压传导到 PTY 读取），连接断开则丢弃。
        if self.tx.send(Message::Text(frame.to_string())).await.is_err() {
            tracing::debug!(session_id = %session_id, "pty_ws: outbound queue closed, output dropped");
        }
    }

    async fn emit_terminated(&self, session_id: &str) {
        let frame = serde_json::json!({
            "kind": "terminated",
            "sessionId": session_id
        });
        let _ = self.tx.send(Message::Text(frame.to_string())).await;
    }
}

async fn handle_socket(state: ServerState, socket: WebSocket) {
    let (tx, mut rx) = mpsc::channel::<Message>(OUTBOUND_CAPACITY);
    let emitter: Arc<dyn PtyEventEmitter> = Arc::new(WsEmitter { tx: tx.clone() });
    let (mut sink, mut stream) = socket.split();
    let mut created: Vec<String> = Vec::new();

    // 发送任务：先把队列里已就绪的帧 `feed` 完再一次 `flush`，每批只建一个超时定时器
    // （旧实现是每条消息一个 5s 定时器，洪峰时定时器创建/销毁本身就是可观开销）。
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
                    sink.feed(msg).await?;
                }
                sink.flush().await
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
                        let (reply, new_session) = dispatch_frame(&state, &emitter, &text).await;
                        if let Some(sid) = new_session {
                            created.push(sid);
                        }
                        // 回复（created / error / pong）与输出共用同一条有界队列：
                        // 队列满时同样靠背压等待，不另开无界通道。
                        if let Some(reply) = reply {
                            if tx.send(reply).await.is_err() {
                                tracing::warn!("pty_ws: failed to queue reply");
                                break;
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
                // 发送任务结束（客户端半死 / 写入失败）时，主循环不能再等客户端帧：
                // 半死连接不会发 close，继续等就等不到收尾（kill 会话与 join）。
                tracing::warn!(result = ?ended, "pty_ws: sender task ended, closing connection");
                break;
            }
        }
    }

    // 先终止本连接创建的会话：reader task 持有 emitter 克隆；不先杀会话，
    // 出站通道收不到关闭信号，sender_task 也就等不到结束。
    for sid in &created {
        let _ = state.pty_sessions.kill(sid).await;
    }
    drop(emitter);
    drop(tx);
    // 发送任务若已在上面结束，JoinHandle 已消费过，不能再次 await。
    if !sender_task.is_finished() {
        let _ = sender_task.await;
    }
}

async fn dispatch_frame(
    state: &ServerState,
    emitter: &Arc<dyn PtyEventEmitter>,
    text: &str,
) -> (Option<Message>, Option<String>) {
    let value: Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(_) => return (Some(error_message(None, "invalid JSON frame")), None),
    };
    let Some(kind) = value.get("kind").and_then(|k| k.as_str()) else {
        return (Some(error_message(None, "frame missing 'kind'")), None);
    };

    match kind {
        // ping/pong 由连接层处理：即时回 pong，不进入业务分发
        "ping" => (Some(Message::Text(serde_json::json!({"kind": "pong"}).to_string())), None),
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
            // 前端可能传入「上次所在目录」（由 shell 通过 OSC 9;9 上报后持久化）。
            // 该目录可能已被删除或改名，直接交给 spawn 会导致会话创建失败，
            // 因此这里校验一次，无效则回退到默认目录，保证终端总能起来。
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

            match state.pty_sessions.create(emitter.clone(), shell, &cwd, cols, rows).await {
                Ok(sid) => {
                    let reply =
                        serde_json::json!({"kind": "created", "sessionId": sid}).to_string();
                    (Some(Message::Text(reply)), Some(sid))
                },
                Err(e) => {
                    tracing::error!(error = %e, "pty_ws: session creation failed");
                    (Some(error_message(None, &e.to_string())), None)
                },
            }
        },
        "input" => {
            let Some(sid) = value.get("sessionId").and_then(|s| s.as_str()) else {
                return (Some(error_message(None, "input frame missing sessionId")), None);
            };
            let data = value.get("data").and_then(|d| d.as_str()).unwrap_or("");
            match state.pty_sessions.write(sid, data).await {
                Ok(()) => (None, None),
                Err(e) => {
                    // 会话不存在通常意味着前端持有了失效的 sessionId（如应用重启后点击恢复的旧标签）。
                    // 记录 WARN，便于定位"终端输入无反应"类问题。
                    tracing::warn!(session_id = %sid, error = %e, "pty_ws: input write failed");
                    (Some(error_message(Some(sid), &e.to_string())), None)
                },
            }
        },
        "resize" => {
            let Some(sid) = value.get("sessionId").and_then(|s| s.as_str()) else {
                return (Some(error_message(None, "resize frame missing sessionId")), None);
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
            match state.pty_sessions.resize(sid, cols, rows).await {
                Ok(()) => (None, None),
                Err(e) => {
                    tracing::warn!(session_id = %sid, error = %e, "pty_ws: resize failed");
                    (Some(error_message(Some(sid), &e.to_string())), None)
                },
            }
        },
        "kill" => {
            let Some(sid) = value.get("sessionId").and_then(|s| s.as_str()) else {
                return (Some(error_message(None, "kill frame missing sessionId")), None);
            };
            match state.pty_sessions.kill(sid).await {
                Ok(()) => (None, None),
                Err(e) => (Some(error_message(Some(sid), &e.to_string())), None),
            }
        },
        _ => (Some(error_message(None, &format!("unknown frame kind: {kind}"))), None),
    }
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
