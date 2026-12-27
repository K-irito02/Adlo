use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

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

/// resize 前排空旧几何输出所需的最小句柄能力（生产为 `WindowsPtyMaster`，测试用脚本化来源）。
trait ResizeDrainSource {
    fn take_ready_result(&mut self) -> Option<std::io::Result<Vec<u8>>>;
    fn is_read_in_flight(&self) -> bool;
    fn has_buffered_output(&self) -> bool;
    fn read_buffered_now(&mut self) -> std::io::Result<Option<Vec<u8>>>;
}

impl ResizeDrainSource for WindowsPtyMaster {
    fn take_ready_result(&mut self) -> Option<std::io::Result<Vec<u8>>> {
        self.take_ready_read()
    }

    fn is_read_in_flight(&self) -> bool {
        self.read_in_progress()
    }

    fn has_buffered_output(&self) -> bool {
        self.output_bytes_available()
    }

    fn read_buffered_now(&mut self) -> std::io::Result<Option<Vec<u8>>> {
        self.read_available_now()
    }
}

/// 在途读且管道可读时等待其落地的 wall-clock 预算；超时即把剩余输出视为 resize 后流。
const RESIZE_DRAIN_WAIT_BUDGET: Duration = Duration::from_millis(50);
/// 无在途读时同步读空管道的 wall-clock 预算；连续输出占满管道时避免长期持有 master 锁。
const RESIZE_DRAIN_PIPE_BUDGET: Duration = Duration::from_millis(50);
/// 等待在途读落地期间的轮询间隔。
const RESIZE_DRAIN_POLL_INTERVAL: Duration = Duration::from_millis(1);

async fn drain_ready_reads(
    source: &mut impl ResizeDrainSource,
    emitter: &dyn PtyEventEmitter,
    session_id: &str,
) -> bool {
    let mut emitted = false;
    while let Some(result) = source.take_ready_result() {
        match result {
            Ok(data) if !data.is_empty() => {
                emitter.emit_output(session_id, &data).await;
                emitted = true;
            },
            Ok(_) => {},
            Err(error) => tracing::debug!(
                error = %error,
                session_id = %session_id,
                "Reader task: pending read failed before resize"
            ),
        }
    }
    emitted
}

/// 在应用 PTY resize 前排空旧几何输出。
///
/// - 已完成的取消/在途读取结果（`Ready`）排空；各退出路径在返回前复检一次，覆盖状态
///   检查间隙刚变成 `Ready` 的读取（`read_buffered_now` 在非 `Idle` 状态也返回
///   `Ok(None)`）；
/// - 无在途读时同步读空管道已缓冲字节（直到 `PeekNamedPipe` 报空），不受固定迭代上限
///   截断，但整段受 [`RESIZE_DRAIN_PIPE_BUDGET`] wall-clock 预算限制；
/// - 在途读且管道可读时以 [`RESIZE_DRAIN_WAIT_BUDGET`] 轮询等待落地；预算耗尽或管道无
///   可读字节时结束等待。仍在途、后续写入或超预算剩余的输出按 resize 后的流处理
///   （边界见 [`PtyEventEmitter::emit_resized`] 文档）。
async fn drain_before_resize(
    source: &mut impl ResizeDrainSource,
    emitter: &dyn PtyEventEmitter,
    session_id: &str,
) {
    let wait_started = tokio::time::Instant::now();
    let mut pipe_drain_started: Option<tokio::time::Instant> = None;
    loop {
        let emitted = drain_ready_reads(source, emitter, session_id).await;

        if source.is_read_in_flight() {
            if source.has_buffered_output() {
                if wait_started.elapsed() < RESIZE_DRAIN_WAIT_BUDGET {
                    tokio::time::sleep(RESIZE_DRAIN_POLL_INTERVAL).await;
                    continue;
                }
                tracing::debug!(
                    session_id = %session_id,
                    budget_ms = RESIZE_DRAIN_WAIT_BUDGET.as_millis(),
                    "Reader task: in-flight read did not land within resize drain budget"
                );
            }
        } else if !emitted {
            let started = *pipe_drain_started.get_or_insert_with(tokio::time::Instant::now);
            if started.elapsed() < RESIZE_DRAIN_PIPE_BUDGET {
                match source.read_buffered_now() {
                    Ok(Some(data)) if !data.is_empty() => {
                        emitter.emit_output(session_id, &data).await;
                        continue;
                    },
                    Ok(_) => {
                        // `Idle` 且管道空，或状态非 `Idle`（如刚完成但尚未取走的 `Ready`）：
                        // 此处进入出口复检，避免把后者误当成管道为空。
                    },
                    Err(error) => {
                        tracing::debug!(
                            error = %error,
                            session_id = %session_id,
                            "Reader task: pipe drain failed before resize"
                        );
                    },
                }
            } else {
                tracing::debug!(
                    session_id = %session_id,
                    budget_ms = RESIZE_DRAIN_PIPE_BUDGET.as_millis(),
                    "Reader task: pipe drain budget exhausted; remaining output is treated as post-resize"
                );
            }
        } else {
            continue;
        }

        // 出口复检：各退出路径在返回前排空一次 `Ready`；若投递了新数据则继续循环，
        // 避免状态检查间隙完成的读取落到 ResizeApplied 之后。
        if drain_ready_reads(source, emitter, session_id).await {
            continue;
        }
        break;
    }
}

/// PTY 事件发射器 trait
#[async_trait::async_trait]
pub trait PtyEventEmitter: Send + Sync + 'static {
    /// 发送 PTY 原始输出字节到终端引擎 / WebSocket
    async fn emit_output(&self, session_id: &str, data: &[u8]);

    /// 通知会话已终止
    async fn emit_terminated(&self, session_id: &str);

    /// 通知一次 PTY resize 已实际应用（或失败）：终端引擎等到该确认后才调整本地网格。
    /// reader 在确认前投递 coalescer 中已读回的输出、取消/在途读取已完成的输出，以及
    /// resize 时管道中仍可读的缓冲字节（受短 wall-clock 预算约束）；resize 时管道无可读
    /// 字节的阻塞读取、超过等待预算仍未落地的在途读取，或连续输出超过同步排空预算时
    /// 剩余的缓冲字节，其后续输出属于 resize 后的流。
    async fn emit_resized(&self, session_id: &str, cols: u16, rows: u16, error: Option<String>);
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
                                // 先投递旧几何下已读入合批器的输出，再在锁内排空已完成的取消/在途
                                // 读取与管道缓冲，最后调整 PTY 尺寸；否则这些字节会在 resize 之后
                                // 按新网格解析，产生残留/错位。
                                if let Some(out) = coalescer.take() {
                                    emitter.emit_output(&sid, &out).await;
                                }
                                let mut error = None;
                                let mut master_missing = false;
                                {
                                    let mut master = master_handle.lock().await;
                                    match master.as_mut() {
                                        Some(m) => {
                                            // 先把旧几何下已缓冲/已完成的输出排空，再调 PTY 尺寸；
                                            // 等待在途读的短预算与降级边界见 `drain_before_resize`。
                                            drain_before_resize(m, emitter.as_ref(), &sid).await;
                                            if let Err(e) = m.resize(WindowSize::new(cols, rows)) {
                                                tracing::warn!(error = %e, session_id = %sid, "Reader task: resize failed");
                                                error = Some(e.to_string());
                                            }
                                        },
                                        None => {
                                            master_missing = true;
                                            error = Some("PTY master unavailable".to_string());
                                        },
                                    }
                                }
                                emitter.emit_resized(&sid, cols, rows, error).await;
                                if master_missing {
                                    break;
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
    use std::cell::{Cell, RefCell};
    use std::collections::VecDeque;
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

        async fn emit_resized(
            &self,
            _session_id: &str,
            _cols: u16,
            _rows: u16,
            _error: Option<String>,
        ) {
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

    struct OrderProbeSession {
        chunks: Mutex<std::collections::VecDeque<Vec<u8>>>,
        command_tx: tokio::sync::mpsc::UnboundedSender<PtyCommand>,
        command_rx: Option<tokio::sync::mpsc::UnboundedReceiver<PtyCommand>>,
        events: tokio::sync::mpsc::UnboundedSender<&'static str>,
    }

    #[async_trait::async_trait]
    impl PtySession for OrderProbeSession {
        fn id(&self) -> &str {
            "pty-order-probe"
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
            if let Some(chunk) = self.chunks.lock().unwrap().pop_front() {
                let len = chunk.len().min(buf.len());
                buf[..len].copy_from_slice(&chunk[..len]);
                let _ = self.events.send("read");
                return Ok(len);
            }
            std::future::pending::<()>().await;
            unreachable!()
        }

        async fn write(&self, _data: &[u8]) -> Result<(), std::io::Error> {
            Ok(())
        }

        async fn resize(&self, cols: u16, rows: u16) -> Result<(), std::io::Error> {
            self.command_tx
                .send(PtyCommand::Resize(cols, rows))
                .map_err(|_| std::io::Error::other("command channel closed"))
        }

        async fn kill(&self) -> Result<(), std::io::Error> {
            Ok(())
        }
    }

    struct OrderProbeEmitter {
        events: tokio::sync::mpsc::UnboundedSender<&'static str>,
    }

    #[async_trait::async_trait]
    impl PtyEventEmitter for OrderProbeEmitter {
        async fn emit_output(&self, _session_id: &str, _data: &[u8]) {
            let _ = self.events.send("output");
        }

        async fn emit_terminated(&self, _session_id: &str) {
            let _ = self.events.send("terminated");
        }

        async fn emit_resized(
            &self,
            _session_id: &str,
            _cols: u16,
            _rows: u16,
            error: Option<String>,
        ) {
            let _ = self.events.send(if error.is_some() { "resized_error" } else { "resized" });
        }
    }

    async fn next_probe_event(
        events: &mut tokio::sync::mpsc::UnboundedReceiver<&'static str>,
    ) -> &'static str {
        for _ in 0..1000 {
            match events.try_recv() {
                Ok(event) => return event,
                Err(tokio::sync::mpsc::error::TryRecvError::Empty) => {
                    tokio::task::yield_now().await
                },
                Err(tokio::sync::mpsc::error::TryRecvError::Disconnected) => {
                    panic!("event channel closed")
                },
            }
        }
        panic!("probe event did not arrive");
    }

    /// 脚本化的 resize 排空来源：模拟在途读迟到落地与不受上限的管道缓冲字节。
    struct ScriptedDrainSource {
        ready: RefCell<VecDeque<std::io::Result<Vec<u8>>>>,
        buffered: RefCell<VecDeque<Vec<u8>>>,
        in_progress: Cell<bool>,
        buffered_available: Cell<bool>,
        /// 空取 `ready` 达到该次数后，在途读才落地（模拟跨 `await` 的阻塞读取完成）。
        empty_ready_calls_before_landing: Cell<usize>,
        landing_data: RefCell<Option<Vec<u8>>>,
        /// 模拟在途读恰在 `is_read_in_flight` 判定期间完成并留下 `Ready`。
        land_during_in_flight_check: Cell<bool>,
        /// 持续输出模式：`read_buffered_now` 每次返回新块（模拟占满管道的高速输出）。
        infinite_chunk: RefCell<Option<Vec<u8>>>,
    }

    impl ScriptedDrainSource {
        fn new() -> Self {
            Self {
                ready: RefCell::new(VecDeque::new()),
                buffered: RefCell::new(VecDeque::new()),
                in_progress: Cell::new(false),
                buffered_available: Cell::new(false),
                empty_ready_calls_before_landing: Cell::new(0),
                landing_data: RefCell::new(None),
                land_during_in_flight_check: Cell::new(false),
                infinite_chunk: RefCell::new(None),
            }
        }

        fn with_in_flight_read(
            data: &[u8],
            empty_ready_calls_before_landing: usize,
            buffered_available: bool,
        ) -> Self {
            let source = Self::new();
            source.in_progress.set(true);
            source.buffered_available.set(buffered_available);
            source.empty_ready_calls_before_landing.set(empty_ready_calls_before_landing);
            *source.landing_data.borrow_mut() = Some(data.to_vec());
            source
        }

        fn with_ready_landing_after_in_flight_check(data: &[u8]) -> Self {
            let source = Self::new();
            source.in_progress.set(true);
            source.land_during_in_flight_check.set(true);
            *source.landing_data.borrow_mut() = Some(data.to_vec());
            source
        }
    }

    impl ResizeDrainSource for ScriptedDrainSource {
        fn take_ready_result(&mut self) -> Option<std::io::Result<Vec<u8>>> {
            if let Some(result) = self.ready.borrow_mut().pop_front() {
                return Some(result);
            }
            if self.land_during_in_flight_check.get() {
                return None;
            }
            if self.in_progress.get() && self.landing_data.borrow().is_some() {
                let remaining = self.empty_ready_calls_before_landing.get();
                if remaining > 0 {
                    self.empty_ready_calls_before_landing.set(remaining - 1);
                    return None;
                }
                self.in_progress.set(false);
                self.buffered_available.set(false);
                let data =
                    self.landing_data.borrow_mut().take().expect("landing data checked above");
                return Some(Ok(data));
            }
            None
        }

        fn is_read_in_flight(&self) -> bool {
            if self.land_during_in_flight_check.get() && self.in_progress.get() {
                self.land_during_in_flight_check.set(false);
                self.in_progress.set(false);
                self.buffered_available.set(false);
                if let Some(data) = self.landing_data.borrow_mut().take() {
                    self.ready.borrow_mut().push_back(Ok(data));
                }
                return false;
            }
            self.in_progress.get()
        }

        fn has_buffered_output(&self) -> bool {
            self.buffered_available.get()
        }

        fn read_buffered_now(&mut self) -> std::io::Result<Option<Vec<u8>>> {
            if !self.in_progress.get() {
                if let Some(chunk) = self.buffered.borrow_mut().pop_front() {
                    return Ok(Some(chunk));
                }
                if let Some(chunk) = self.infinite_chunk.borrow().clone() {
                    return Ok(Some(chunk));
                }
            }
            Ok(None)
        }
    }

    struct TickingEmitter {
        output: Mutex<Vec<u8>>,
    }

    #[async_trait::async_trait]
    impl PtyEventEmitter for TickingEmitter {
        async fn emit_output(&self, _session_id: &str, data: &[u8]) {
            tokio::time::sleep(Duration::from_millis(1)).await;
            self.output.lock().unwrap().extend_from_slice(data);
        }

        async fn emit_terminated(&self, _session_id: &str) {}

        async fn emit_resized(
            &self,
            _session_id: &str,
            _cols: u16,
            _rows: u16,
            _error: Option<String>,
        ) {
        }
    }

    #[tokio::test(start_paused = true)]
    async fn drain_before_resize_waits_for_in_flight_read_with_buffered_output() {
        // 管道可读但在途读尚未落地：本用例断言轮询等待到读取落地并先投递，再结束排空。
        let mut source = ScriptedDrainSource::with_in_flight_read(b"OLD_IN_FLIGHT", 2, true);
        let emitter = RecordingEmitter::default();

        drain_before_resize(&mut source, &emitter, "pty-drain-wait").await;

        assert_eq!(emitter.output.lock().unwrap().as_slice(), b"OLD_IN_FLIGHT");
        assert!(!source.is_read_in_flight());
    }

    #[tokio::test(start_paused = true)]
    async fn drain_before_resize_catches_read_landing_during_final_recheck() {
        // 管道无可读字节时判定结束等待，但读取恰在状态检查与退出间落地：本用例断言
        // 退出前的无条件复检会投递该结果，避免其落到 ResizeApplied 之后。
        let mut source = ScriptedDrainSource::with_in_flight_read(b"LANDED_LATE", 1, false);
        let emitter = RecordingEmitter::default();

        drain_before_resize(&mut source, &emitter, "pty-drain-final").await;

        assert_eq!(emitter.output.lock().unwrap().as_slice(), b"LANDED_LATE");
    }

    #[tokio::test]
    async fn drain_before_resize_catches_ready_result_landing_after_in_flight_check() {
        // `is_read_in_flight` 遇到刚完成的结果返回 false，`read_buffered_now` 对非 Idle
        // 状态返回 Ok(None)：本用例断言出口复检仍会投递该 Ready 结果。
        let mut source =
            ScriptedDrainSource::with_ready_landing_after_in_flight_check(b"READY_AFTER_CHECK");
        let emitter = RecordingEmitter::default();

        drain_before_resize(&mut source, &emitter, "pty-drain-ready-race").await;

        assert_eq!(emitter.output.lock().unwrap().as_slice(), b"READY_AFTER_CHECK");
    }

    #[tokio::test(start_paused = true)]
    async fn drain_before_resize_bounds_continuous_buffered_output_by_pipe_budget() {
        // 持续输出占满管道：本用例断言同步排空在 wall-clock 预算内返回并已投递部分数据，
        // 验证持有 master 锁的 resize 排空循环在预算内结束。
        let mut source = ScriptedDrainSource::new();
        *source.infinite_chunk.borrow_mut() = Some(vec![b'y'; 64]);
        let emitter = TickingEmitter { output: Mutex::new(Vec::new()) };

        tokio::time::timeout(
            Duration::from_secs(1),
            drain_before_resize(&mut source, &emitter, "pty-drain-pipe-budget"),
        )
        .await
        .expect("continuous pipe output must stop at pipe drain budget");

        let emitted = emitter.output.lock().unwrap().len();
        assert!(emitted > 0, "helper must emit buffered output before budget");
        assert!(emitted < 64 * 1000, "helper must stop at budget before draining endless output");
    }

    #[tokio::test]
    async fn drain_before_resize_drains_buffered_pipe_bytes_without_iteration_cap() {
        // 连续缓冲字节超过旧实现的 64 次上限：本用例断言无在途读时同步读空管道全部字节再 resize。
        let mut source = ScriptedDrainSource::new();
        {
            let mut buffered = source.buffered.borrow_mut();
            for _ in 0..70 {
                buffered.push_back(vec![b'x'; 8]);
            }
        }
        let emitter = RecordingEmitter::default();

        drain_before_resize(&mut source, &emitter, "pty-drain-all").await;

        assert_eq!(emitter.output.lock().unwrap().len(), 70 * 8);
        assert!(source.buffered.borrow().is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn drain_before_resize_gives_up_after_wait_budget_for_stuck_read() {
        // 在途读始终不落地时以短 wall-clock 预算退出，不能无限阻塞 resize。
        let mut source = ScriptedDrainSource::new();
        source.in_progress.set(true);
        source.buffered_available.set(true);
        let emitter = RecordingEmitter::default();

        tokio::time::timeout(
            Duration::from_secs(1),
            drain_before_resize(&mut source, &emitter, "pty-drain-budget"),
        )
        .await
        .expect("drain must return after wait budget");

        assert!(source.is_read_in_flight());
        assert!(emitter.output.lock().unwrap().is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn flushes_coalesced_old_output_before_applying_pty_resize() {
        let (event_tx, mut event_rx) = tokio::sync::mpsc::unbounded_channel();
        let (command_tx, command_rx) = tokio::sync::mpsc::unbounded_channel();
        let session = OrderProbeSession {
            chunks: Mutex::new(std::collections::VecDeque::from([b"OLD_WIDE_FRAME".to_vec()])),
            command_tx,
            command_rx: Some(command_rx),
            events: event_tx.clone(),
        };
        let manager = AsyncSessionManager::with_test_session(Box::new(session));
        let emitter = Arc::new(OrderProbeEmitter { events: event_tx });
        let session_id = manager.create(emitter, "cmd", "", 20, 4).await.expect("create");
        assert_eq!(next_probe_event(&mut event_rx).await, "read");

        // 旧几何输出已读入合批器、暂停时钟让 8ms 定时器不先行落地；此时下发 resize：
        // 期望先投递旧输出，再应用并确认 PTY resize（fake master=None 在确认后结束任务）。
        manager.resize(&session_id, 10, 4).await.expect("resize queued");

        let first = next_probe_event(&mut event_rx).await;
        let second = next_probe_event(&mut event_rx).await;
        assert_eq!(
            (first, second),
            ("output", "resized_error"),
            "coalesced pre-resize output must be emitted before PTY resize is applied"
        );
    }

    #[tokio::test]
    async fn drain_before_resize_emits_ready_result_left_by_cancelled_read() {
        // 读取在途时被 Resize 取消并留下已完成结果：helper 返回前先投递该旧几何输出。
        let mut source = ScriptedDrainSource::new();
        source.ready.borrow_mut().push_back(Ok(b"OLD_CANCELLED_READ".to_vec()));
        let emitter = RecordingEmitter::default();

        drain_before_resize(&mut source, &emitter, "pty-drain-ready").await;

        assert_eq!(emitter.output.lock().unwrap().as_slice(), b"OLD_CANCELLED_READ");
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
