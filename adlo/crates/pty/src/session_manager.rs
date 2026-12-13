use std::collections::HashMap;
use std::sync::Arc;

use rust_pty::{PtyMaster, WindowSize};
use tokio::io::AsyncWriteExt;
use tokio::sync::RwLock;

use crate::coalesce::OutputCoalescer;
use crate::rust_pty_impl::{PtyCommand, RustPtySystemImpl};
use crate::shell_resolver::ShellResolver;
use crate::traits::{PtySession, PtyStatus, PtySystem};
use adl_errors::AppError;

/// 等待输出合批的落地截止时间；`None`（无待落地内容）时不会就绪，空闲会话不会被唤醒。
async fn wait_for_flush(deadline: Option<std::time::Instant>) {
    match deadline {
        Some(at) => tokio::time::sleep_until(tokio::time::Instant::from_std(at)).await,
        None => std::future::pending::<()>().await,
    }
}

/// PTY 事件发射器 trait
#[async_trait::async_trait]
pub trait PtyEventEmitter: Send + Sync + 'static {
    /// 发送 PTY 输出到 WebSocket
    async fn emit_output(&self, session_id: &str, data: &str);

    /// 通知会话已终止
    async fn emit_terminated(&self, session_id: &str);
}

/// 会话句柄
pub struct PtySessionHandle {
    pub session: Arc<dyn PtySession>,
    pub reader_task: tokio::task::JoinHandle<()>,
}

/// 异步 SessionManager
pub struct AsyncSessionManager {
    sessions: Arc<RwLock<HashMap<String, PtySessionHandle>>>,
    pty_system: RustPtySystemImpl,
}

impl Default for AsyncSessionManager {
    fn default() -> Self {
        Self::new()
    }
}

impl AsyncSessionManager {
    pub fn new() -> Self {
        Self { sessions: Arc::new(RwLock::new(HashMap::new())), pty_system: RustPtySystemImpl }
    }

    /// 创建新的 PTY 会话
    pub async fn create(
        &self,
        emitter: Arc<dyn PtyEventEmitter>,
        shell: &str,
        cwd: &str,
        cols: u16,
        rows: u16,
    ) -> Result<String, AppError> {
        let resolution =
            ShellResolver::resolve(shell).map_err(|e| AppError::Terminal(e.message()))?;

        tracing::trace!(
            program = %resolution.program,
            args = ?resolution.args,
            "Shell resolved"
        );

        let mut session = self
            .pty_system
            .spawn(&resolution.program, &resolution.args, cwd, cols, rows)
            .await
            .map_err(|e| {
                tracing::error!(error = %e, "Failed to spawn PTY session");
                AppError::Terminal(format!("failed to create PTY session: {}", e))
            })?;

        let mut command_rx =
            session.take_command_rx().expect("command receiver must exist after spawn");
        let master_handle = session.master_handle();
        let session_id = session.id().to_string();
        let session = Arc::from(session);

        tracing::debug!(session_id = %session_id, "PTY session spawned, starting reader task");

        // Spawn reader task as a separate tokio task. The reader task runs a
        // select loop over the PTY read and the command channel: writes/resizes
        // are queued (non-blocking) and applied here by cancelling the pending
        // read (releasing the master Mutex) before acquiring it. This prevents
        // a blocking read from holding the master Mutex for up to 30s, which
        // previously starved writes and, via the sessions RwLock, blocked
        // create()/kill() — the root cause of "PTY create timed out".
        let session_clone = Arc::clone(&session);
        let sessions = Arc::clone(&self.sessions);
        let sid = session_id.clone();
        let reader_task = tokio::spawn(async move {
            tracing::debug!(session_id = %sid, "Reader task started");
            let mut buf = [0u8; 4096];
            // 跨读边界保留不完整的 UTF-8 尾字节，避免 from_utf8_lossy 产生乱码
            let mut carry: Vec<u8> = Vec::new();
            // [ADL-DEBUG] 编码探针：每会话只记录一次「首个含非 ASCII 字节的输出块」的原始十六进制， hygiene-allow: encoding sample
            // 用于验证 PowerShell 是否已按 UTF-8 输出（中文 UTF-8 为 e4 b8 ad e6 96 87，GBK 为 d6 d0 ce c4）。
            let mut encoding_probe_logged = false;
            // 输出合批：把逐行小块攒成 ≤32 KiB / ≤8 ms 的批，降低帧数与主线程压力。
            let mut coalescer = OutputCoalescer::default();
            loop {
                // 没有待落地内容时该分支不会就绪（不会空转）。
                let flush_deadline = coalescer.deadline();
                tokio::select! {
                    read_result = session_clone.read(&mut buf) => {
                        match read_result {
                            Ok(0) => {
                                tracing::trace!(session_id = %sid, "Reader task: EOF received");
                                break;
                            },
                            Ok(n) => {
                                tracing::trace!(session_id = %sid, bytes = n, "Reader task: read output");
                                if !encoding_probe_logged && buf[..n].iter().any(|b| *b >= 0x80) {
                                    encoding_probe_logged = true;
                                    let sample_len = n.min(96);
                                    let raw = &buf[..sample_len];
                                    let hex = raw
                                        .iter()
                                        .map(|b| format!("{b:02x}"))
                                        .collect::<Vec<_>>()
                                        .join(" ");
                                    tracing::debug!(
                                        session_id = %sid,
                                        shell = %session_clone.shell(),
                                        bytes = n,
                                        hex = %hex,
                                        lossy = %String::from_utf8_lossy(raw),
                                        "[ADL-DEBUG] pty first non-ASCII output sample (verify UTF-8)" // hygiene-allow: encoding sample
                                    );
                                }
                                carry.extend_from_slice(&buf[..n]);
                                // 将 carry 切分为可发射部分，仅保留末尾不完整的 UTF-8 尾字节。
                                // 无效序列（如中文 Windows cmd 的 GBK 输出）逐字节 lossy，
                                // 但本次读的发射内容累积后一次性发出，避免产生大量单字符 WS 帧。
                                let mut to_emit = String::new();
                                loop {
                                    match std::str::from_utf8(&carry) {
                                        Ok(_) => {
                                            to_emit.push_str(&String::from_utf8_lossy(&carry));
                                            carry.clear();
                                            break;
                                        },
                                        Err(e) => {
                                            let valid_len = e.valid_up_to();
                                            if valid_len > 0 {
                                                to_emit.push_str(
                                                    &String::from_utf8_lossy(&carry[..valid_len]),
                                                );
                                                carry.drain(..valid_len);
                                                continue;
                                            }
                                            match e.error_len() {
                                                // 末尾不完整序列：保留待下一次读补齐
                                                None => break,
                                                // 无效字节：以替换符累积，本次读末统一发射
                                                Some(_) => {
                                                    to_emit.push('\u{FFFD}');
                                                    carry.drain(..1);
                                                },
                                            }
                                        },
                                    }
                                }
                                if coalescer.push(&to_emit) {
                                    if let Some(out) = coalescer.take() {
                                        emitter.emit_output(&sid, &out).await;
                                    }
                                }
                            },
                            Err(e) => {
                                tracing::warn!(error = %e, session_id = %sid, "Reader task: read error");
                                break;
                            },
                        }
                    }
                    _ = wait_for_flush(flush_deadline) => {
                        // 攒批到期（或无新输出到达时的尾批）：整批投递。
                        if let Some(out) = coalescer.take() {
                            emitter.emit_output(&sid, &out).await;
                        }
                    }
                    cmd = command_rx.recv() => {
                        match cmd {
                            Some(PtyCommand::Write(data)) => {
                                tracing::trace!(session_id = %sid, bytes = data.len(), "Reader task: applying write");
                                let mut master = master_handle.lock().await;
                                match master.as_mut() {
                                    Some(m) => {
                                        // rust-pty 的 poll_write 为同步阻塞 WriteFile（4KB 字节模式管道），
                                        // 且不返回 Pending（timeout 无法中断，仅尽力而为）。
                                        // 分块 ≤4KB 限制单次阻塞时长；子进程长期不读输入时，
                                        // 写超时（若有）后丢弃余量，避免读循环饿死。
                                        for chunk in data.chunks(4096) {
                                            match tokio::time::timeout(
                                                std::time::Duration::from_secs(5),
                                                m.write(chunk),
                                            )
                                            .await
                                            {
                                                Ok(Ok(0)) => break,
                                                Ok(Ok(_)) => {},
                                                Ok(Err(e)) => {
                                                    tracing::warn!(error = %e, session_id = %sid, "Reader task: master write failed");
                                                    break;
                                                },
                                                Err(_) => {
                                                    tracing::warn!(session_id = %sid, "Reader task: master write timed out, dropping remaining input");
                                                    break;
                                                },
                                            }
                                        }
                                    },
                                    None => break,
                                }
                            },
                            Some(PtyCommand::Resize(cols, rows)) => {
                                tracing::trace!(session_id = %sid, cols = cols, rows = rows, "Reader task: applying resize");
                                let master = master_handle.lock().await;
                                match master.as_ref() {
                                    Some(m) => {
                                        if let Err(e) = m.resize(WindowSize::new(cols, rows)) {
                                            tracing::warn!(error = %e, session_id = %sid, "Reader task: resize failed");
                                        }
                                    },
                                    None => break,
                                }
                            },
                            None => {
                                tracing::trace!(session_id = %sid, "Reader task: command channel closed");
                                break;
                            },
                        }
                    }
                }
            }

            // 收尾：把尚未落地的尾批发完（顺序必须在 terminated 之前）。
            if let Some(out) = coalescer.take() {
                emitter.emit_output(&sid, &out).await;
            }

            // 会话自然退出（EOF/错误）：从会话表移除自身并结束子进程，
            // 避免死标签与 list() 永久显示 Running。
            sessions.write().await.remove(&sid);
            if let Err(e) = session_clone.kill().await {
                tracing::warn!(error = %e, session_id = %sid, "Reader task: kill child failed");
            }
            tracing::debug!(session_id = %sid, "Reader task finished, emitting terminated");
            emitter.emit_terminated(&sid).await;
        });

        let mut sessions = self.sessions.write().await;
        let handle = PtySessionHandle { session, reader_task };
        // 竞态防护：若会话在插入前已快速退出（如 `cmd /c exit`，reader 自清理先于插入），
        // 则不保留僵尸条目，避免 list() 永久显示 Running。
        if handle.reader_task.is_finished() {
            tracing::warn!(session_id = %session_id, "PTY session exited before registration, discarding");
            return Err(AppError::Terminal("PTY session exited immediately".to_string()));
        }
        sessions.insert(session_id.clone(), handle);

        tracing::info!(session_id = %session_id, shell = %shell, "pty session created successfully");
        Ok(session_id)
    }

    /// 向会话写入数据（非阻塞：入队后立即返回，由 reader task 应用到 master）
    pub async fn write(&self, session_id: &str, data: &str) -> Result<(), AppError> {
        let session = {
            let sessions = self.sessions.read().await;
            match sessions.get(session_id) {
                Some(handle) => Arc::clone(&handle.session),
                None => {
                    return Err(AppError::NotFound(format!(
                        "pty session not found: {}",
                        session_id
                    )));
                },
            }
        };
        tracing::trace!(session_id = %session_id, bytes = data.len(), "write queued to session");
        session
            .write(data.as_bytes())
            .await
            .map_err(|e| AppError::Terminal(format!("write failed: {}", e)))
    }

    /// 调整会话尺寸（非阻塞：入队后立即返回，由 reader task 应用到 master）
    pub async fn resize(&self, session_id: &str, cols: u16, rows: u16) -> Result<(), AppError> {
        let session = {
            let sessions = self.sessions.read().await;
            match sessions.get(session_id) {
                Some(handle) => Arc::clone(&handle.session),
                None => {
                    return Err(AppError::NotFound(format!(
                        "pty session not found: {}",
                        session_id
                    )));
                },
            }
        };
        tracing::trace!(session_id = %session_id, cols = cols, rows = rows, "resize queued to session");
        session
            .resize(cols, rows)
            .await
            .map_err(|e| AppError::Terminal(format!("resize failed: {}", e)))
    }

    /// 终止会话
    pub async fn kill(&self, session_id: &str) -> Result<(), AppError> {
        let handle = {
            let mut sessions = self.sessions.write().await;
            sessions.remove(session_id)
        }
        .ok_or_else(|| AppError::NotFound(format!("pty session not found: {}", session_id)))?;

        handle.reader_task.abort();
        handle
            .session
            .kill()
            .await
            .map_err(|e| AppError::Terminal(format!("kill failed: {}", e)))?;

        tracing::info!(session_id = %session_id, "pty session killed");
        Ok(())
    }

    /// 列出所有会话
    pub async fn list(&self) -> Result<Vec<PtySessionInfo>, AppError> {
        let sessions = self.sessions.read().await;
        let infos = sessions
            .iter()
            .map(|(id, handle)| PtySessionInfo {
                session_id: id.clone(),
                shell: handle.session.shell().to_string(),
                cwd: handle.session.cwd().to_string(),
                cols: handle.session.size().0,
                rows: handle.session.size().1,
                status: handle.session.status(),
            })
            .collect();
        Ok(infos)
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PtySessionInfo {
    pub session_id: String,
    pub shell: String,
    pub cwd: String,
    pub cols: u16,
    pub rows: u16,
    pub status: PtyStatus,
}

use static_assertions::assert_impl_all;
assert_impl_all!(AsyncSessionManager: Send, Sync);
assert_impl_all!(PtySessionHandle: Send, Sync);
