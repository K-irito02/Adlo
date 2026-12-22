use std::collections::HashMap;
use std::sync::Arc;

use rust_pty::{PtyMaster, WindowSize, WindowsPtyMaster};
use tokio::io::AsyncWriteExt;
use tokio::sync::RwLock;

use crate::coalesce::OutputCoalescer;
use crate::rust_pty_impl::{PtyCommand, PtyStatus, RustPtySessionImpl, RustPtySystemImpl};
use crate::shell_resolver::ShellResolver;
use adl_errors::AppError;

/// 等待输出合批的落地截止时间；`None`（无待落地内容）时不会就绪，空闲会话不会被唤醒。
async fn wait_for_flush(deadline: Option<std::time::Instant>) {
    match deadline {
        Some(at) => tokio::time::sleep_until(tokio::time::Instant::from_std(at)).await,
        None => std::future::pending::<()>().await,
    }
}

/// 把一次 PTY read 的原始字节交给合批器；达到字节上限时立即投递给 emitter。
async fn forward_raw_output(
    coalescer: &mut OutputCoalescer,
    emitter: &dyn PtyEventEmitter,
    session_id: &str,
    chunk: &[u8],
) {
    if coalescer.push(chunk) {
        if let Some(out) = coalescer.take() {
            emitter.emit_output(session_id, &out).await;
        }
    }
}

/// PTY 事件发射器 trait
#[async_trait::async_trait]
pub trait PtyEventEmitter: Send + Sync + 'static {
    /// 发送 PTY 原始输出字节到终端引擎 / WebSocket
    async fn emit_output(&self, session_id: &str, data: &[u8]);

    /// 通知会话已终止
    async fn emit_terminated(&self, session_id: &str);
}

/// PTY 会话的共享操作面：生产实现为 `RustPtySessionImpl`，测试可注入分块输出会话。
#[async_trait::async_trait]
trait PtySession: Send + Sync {
    fn id(&self) -> &str;
    fn shell(&self) -> &str;
    fn cwd(&self) -> &str;
    fn status(&self) -> PtyStatus;
    fn size(&self) -> (u16, u16);
    fn master_handle(&self) -> Arc<tokio::sync::Mutex<Option<WindowsPtyMaster>>>;
    fn take_command_rx(&mut self) -> Option<tokio::sync::mpsc::UnboundedReceiver<PtyCommand>>;
    async fn read(&self, buf: &mut [u8]) -> Result<usize, std::io::Error>;
    async fn write(&self, data: &[u8]) -> Result<(), std::io::Error>;
    async fn resize(&self, cols: u16, rows: u16) -> Result<(), std::io::Error>;
    async fn kill(&self) -> Result<(), std::io::Error>;
}

#[async_trait::async_trait]
impl PtySession for RustPtySessionImpl {
    fn id(&self) -> &str {
        RustPtySessionImpl::id(self)
    }

    fn shell(&self) -> &str {
        RustPtySessionImpl::shell(self)
    }

    fn cwd(&self) -> &str {
        RustPtySessionImpl::cwd(self)
    }

    fn status(&self) -> PtyStatus {
        RustPtySessionImpl::status(self)
    }

    fn size(&self) -> (u16, u16) {
        RustPtySessionImpl::size(self)
    }

    fn master_handle(&self) -> Arc<tokio::sync::Mutex<Option<WindowsPtyMaster>>> {
        RustPtySessionImpl::master_handle(self)
    }

    fn take_command_rx(&mut self) -> Option<tokio::sync::mpsc::UnboundedReceiver<PtyCommand>> {
        RustPtySessionImpl::take_command_rx(self)
    }

    async fn read(&self, buf: &mut [u8]) -> Result<usize, std::io::Error> {
        RustPtySessionImpl::read(self, buf).await
    }

    async fn write(&self, data: &[u8]) -> Result<(), std::io::Error> {
        RustPtySessionImpl::write(self, data).await
    }

    async fn resize(&self, cols: u16, rows: u16) -> Result<(), std::io::Error> {
        RustPtySessionImpl::resize(self, cols, rows).await
    }

    async fn kill(&self) -> Result<(), std::io::Error> {
        RustPtySessionImpl::kill(self).await
    }
}

/// 会话句柄
pub struct PtySessionHandle {
    session: Arc<dyn PtySession>,
    pub reader_task: tokio::task::JoinHandle<()>,
}

/// 异步 SessionManager
pub struct AsyncSessionManager {
    sessions: Arc<RwLock<HashMap<String, PtySessionHandle>>>,
    pty_system: RustPtySystemImpl,
    #[cfg(test)]
    test_session: std::sync::Mutex<Option<Box<dyn PtySession>>>,
}

impl Default for AsyncSessionManager {
    fn default() -> Self {
        Self::new()
    }
}

impl AsyncSessionManager {
    pub fn new() -> Self {
        Self {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            pty_system: RustPtySystemImpl,
            #[cfg(test)]
            test_session: std::sync::Mutex::new(None),
        }
    }

    #[cfg(test)]
    fn with_test_session(session: Box<dyn PtySession>) -> Self {
        Self {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            pty_system: RustPtySystemImpl,
            test_session: std::sync::Mutex::new(Some(session)),
        }
    }

    async fn spawn_session(
        pty_system: &RustPtySystemImpl,
        shell: &str,
        cwd: &str,
        cols: u16,
        rows: u16,
    ) -> Result<Box<dyn PtySession>, AppError> {
        let resolution =
            ShellResolver::resolve(shell).map_err(|e| AppError::Terminal(e.message()))?;

        tracing::trace!(
            program = %resolution.program,
            args = ?resolution.args,
            "Shell resolved"
        );

        let session = pty_system
            .spawn(&resolution.program, &resolution.args, cwd, cols, rows)
            .await
            .map_err(|e| {
                tracing::error!(error = %e, "Failed to spawn PTY session");
                AppError::Terminal(format!("failed to create PTY session: {}", e))
            })?;
        Ok(Box::new(session))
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
        #[cfg(test)]
        let mut session: Box<dyn PtySession> = {
            let injected = self.test_session.lock().expect("test session lock").take();
            match injected {
                Some(session) => session,
                None => Self::spawn_session(&self.pty_system, shell, cwd, cols, rows).await?,
            }
        };
        #[cfg(not(test))]
        let mut session: Box<dyn PtySession> =
            Self::spawn_session(&self.pty_system, shell, cwd, cols, rows).await?;

        let mut command_rx =
            session.take_command_rx().expect("command receiver must exist after spawn");
        let master_handle = session.master_handle();
        let session_id = session.id().to_string();
        let session: Arc<dyn PtySession> = Arc::from(session);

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
            // [ADL-DEBUG] 编码探针：每会话只记录一次「首个含非 ASCII 字节的输出块」的原始十六进制， hygiene-allow: encoding sample
            // 用于验证 PowerShell 是否已按 UTF-8 输出（中文 UTF-8 为 e4 b8 ad e6 96 87，GBK 为 d6 d0 ce c4）。
            let mut encoding_probe_logged = false;
            // 输出合批：按目标 32 KiB / 8 ms 攒批（越过目标时整块落地，单批实际长度可超过一个块）。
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
                                forward_raw_output(&mut coalescer, emitter.as_ref(), &sid, &buf[..n])
                                    .await;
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

            // 会话自然退出（EOF/错误）：结束子进程并通知 terminated 后再移除会话条目，
            // 使 reader task 运行期间由 create 插入的条目也会被清理（避免 list() 显示僵尸 Running）。
            if let Err(e) = session_clone.kill().await {
                tracing::warn!(error = %e, session_id = %sid, "Reader task: kill child failed");
            }
            tracing::debug!(session_id = %sid, "Reader task finished, emitting terminated");
            emitter.emit_terminated(&sid).await;
            sessions.write().await.remove(&sid);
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

    /// 写入原始字节（键盘编码结果 / 终端协议应答等）
    pub async fn write_bytes(&self, session_id: &str, data: &[u8]) -> Result<(), AppError> {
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
        session.write(data).await.map_err(|e| AppError::Terminal(format!("write failed: {}", e)))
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    struct RecordingEmitter {
        output: Mutex<Vec<u8>>,
        terminated: Mutex<bool>,
    }

    #[async_trait::async_trait]
    impl PtyEventEmitter for RecordingEmitter {
        async fn emit_output(&self, _session_id: &str, data: &[u8]) {
            self.output.lock().unwrap().extend_from_slice(data);
        }

        async fn emit_terminated(&self, _session_id: &str) {
            *self.terminated.lock().unwrap() = true;
        }
    }

    #[cfg(test)]
    struct FakePtySession {
        chunks: Mutex<std::collections::VecDeque<Vec<u8>>>,
        _command_tx: tokio::sync::mpsc::UnboundedSender<PtyCommand>,
        command_rx: Option<tokio::sync::mpsc::UnboundedReceiver<PtyCommand>>,
    }

    #[cfg(test)]
    impl FakePtySession {
        fn new(chunks: Vec<Vec<u8>>) -> Self {
            let (command_tx, command_rx) = tokio::sync::mpsc::unbounded_channel();
            Self {
                chunks: Mutex::new(chunks.into()),
                _command_tx: command_tx,
                command_rx: Some(command_rx),
            }
        }
    }

    #[cfg(test)]
    #[async_trait::async_trait]
    impl PtySession for FakePtySession {
        fn id(&self) -> &str {
            "pty-fake"
        }

        fn shell(&self) -> &str {
            "cmd"
        }

        fn cwd(&self) -> &str {
            ""
        }

        fn status(&self) -> PtyStatus {
            PtyStatus::Running
        }

        fn size(&self) -> (u16, u16) {
            (20, 4)
        }

        fn master_handle(&self) -> Arc<tokio::sync::Mutex<Option<WindowsPtyMaster>>> {
            Arc::new(tokio::sync::Mutex::new(None))
        }

        fn take_command_rx(&mut self) -> Option<tokio::sync::mpsc::UnboundedReceiver<PtyCommand>> {
            self.command_rx.take()
        }

        async fn read(&self, buf: &mut [u8]) -> Result<usize, std::io::Error> {
            let mut chunks = self.chunks.lock().unwrap();
            match chunks.pop_front() {
                Some(chunk) => {
                    let len = chunk.len().min(buf.len());
                    buf[..len].copy_from_slice(&chunk[..len]);
                    Ok(len)
                },
                None => Ok(0),
            }
        }

        async fn write(&self, _data: &[u8]) -> Result<(), std::io::Error> {
            Ok(())
        }

        async fn resize(&self, _cols: u16, _rows: u16) -> Result<(), std::io::Error> {
            Ok(())
        }

        async fn kill(&self) -> Result<(), std::io::Error> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn create_reader_forwards_raw_chunks_without_lossy_conversion() {
        let session = FakePtySession::new(vec![vec![0xff, 0xfe, 0x80, 0xe4, 0xb8], vec![0xad]]);
        let manager = AsyncSessionManager::with_test_session(Box::new(session));
        let emitter = Arc::new(RecordingEmitter::default());
        let session_id = manager.create(emitter.clone(), "cmd", "", 20, 4).await.expect("create");
        assert_eq!(session_id, "pty-fake");

        let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(2);
        loop {
            if *emitter.terminated.lock().unwrap() {
                break;
            }
            assert!(tokio::time::Instant::now() < deadline, "reader task did not terminate");
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        assert_eq!(
            emitter.output.lock().unwrap().as_slice(),
            &[0xff, 0xfe, 0x80, 0xe4, 0xb8, 0xad][..]
        );
        for _ in 0..100 {
            if manager.list().await.expect("list").is_empty() {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        panic!("terminated session should be removed");
    }
}

use static_assertions::assert_impl_all;
assert_impl_all!(AsyncSessionManager: Send, Sync);
assert_impl_all!(PtySessionHandle: Send, Sync);
