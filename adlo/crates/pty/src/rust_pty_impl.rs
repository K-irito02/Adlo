use std::collections::HashMap;
use std::ffi::OsString;
use std::sync::Arc;
use std::sync::atomic::{AtomicU16, Ordering};

use async_trait::async_trait;
use rust_pty::{
    NativePtySystem, PtyConfig, PtySystem as RustPtySystem, WindowsPtyChild, WindowsPtyMaster,
};
use tokio::io::AsyncReadExt;
use tokio::sync::Mutex;

use crate::traits::{PtySession, PtyStatus, PtySystem};

/// 注入给所有终端会话的环境变量。
///
/// 1. `LANG`：MSYS/Git for Windows 工具（如 `ls`）会依据 locale 的字符集决定如何输出非
///    ASCII 文件名：未设置 `LANG`/`LC_*` 时按 C locale 处理，把中文文件名转义成
///    `$'\344\270\264...'`（八进制字节转义）形式。注入 UTF-8 locale 后按 UTF-8 原样输出。
/// 2. 壳层集成（`shell_integration_env`）：cmd / bash 通过环境变量注入 OSC 9;9
///    当前目录上报（PowerShell 走启动参数），供重启后恢复「上次所在目录」。
///
/// 与继承环境合并。`LANG` 与托管强制键（`XDG_*`、`OPENCODE_DISABLE_AUTOUPDATE`）覆盖
/// 用户值；其余托管变量（如 `OPENCODE_DB`）尊重用户已设的非空值，空值视为未设置。
fn terminal_env(program: &str) -> HashMap<OsString, OsString> {
    let mut env = HashMap::new();
    env.insert(OsString::from("LANG"), OsString::from("en_US.UTF-8"));
    // 宿主托管 CLI 的 bin 目录前置到 PATH（只影响本会话，见 ADR-0005）。
    // 沿用继承环境的键名大小写，避免 Windows 下 Path/PATH 重复。
    let inherited = std::env::vars_os().find(|(k, _)| k.eq_ignore_ascii_case("PATH"));
    let (path_key, path_value) = match inherited {
        Some((k, v)) => (k, Some(v)),
        None => (OsString::from("PATH"), None),
    };
    // 一次快照同时取 PATH 与环境变量：避免两次加锁读到切换前后的不同状态。
    let managed = crate::managed_bins::managed_state();
    if let Some(path) = crate::managed_bins::terminal_path_from(&managed.dirs, path_value.as_ref())
    {
        env.insert(path_key, path);
    }
    // 托管 CLI 的数据隔离变量（如 OpenCode 的 OPENCODE_DB）：用户已显式设置时尊重用户值；
    // 空值（`KEY=`）按未设置处理，否则托管 CLI 会拿到空路径直接失败。
    // 例外：XDG_* 与 OPENCODE_DISABLE_AUTOUPDATE 属强制托管策略，必须覆盖用户值。
    for (key, value) in managed.env {
        let forced = crate::managed_bins::is_forced_managed_key(&key);
        if forced
            || !crate::managed_bins::user_value_blocks_injection(std::env::var_os(&key).as_ref())
        {
            env.insert(key, value);
        }
    }
    let injected = crate::shell_resolver::shell_integration_env(program);
    if !injected.is_empty() {
        tracing::debug!(
            program = %program,
            keys = ?injected.iter().map(|(k, _)| *k).collect::<Vec<_>>(),
            "rust-pty: injecting shell integration env (OSC 9;9 cwd reporting)"
        );
    }
    for (key, value) in injected {
        env.insert(OsString::from(key), OsString::from(value));
    }
    env
}

/// 发往 reader task 的 PTY 命令。
///
/// 写入输入 / 调整尺寸不再直接持有 master Mutex（reader task 在阻塞读期间
/// 独占该锁），而是通过无界通道排队，由 reader task 在 select 循环中消费并
/// 应用到 master，从而避免 WS 处理循环被 PTY 锁阻塞。
pub enum PtyCommand {
    /// 写入终端输入
    Write(Vec<u8>),
    /// 调整终端尺寸
    Resize(u16, u16),
}

/// rust-pty 的 PTY 系统实现
pub struct RustPtySystemImpl;

#[async_trait]
impl PtySystem for RustPtySystemImpl {
    type Session = RustPtySessionImpl;

    async fn spawn(
        &self,
        program: &str,
        args: &[String],
        cwd: &str,
        cols: u16,
        rows: u16,
    ) -> Result<Self::Session, std::io::Error> {
        tracing::debug!(
            program = %program,
            args = ?args,
            cwd = %cwd,
            cols = cols,
            rows = rows,
            "rust-pty: spawning PTY session"
        );

        // 首次建会话前安装外挂 conpty.dll（失败时静默回退 in-box，见模块文档）。
        #[cfg(windows)]
        crate::conpty_library::ensure_conpty_library();

        let config = PtyConfig {
            window_size: (cols, rows),
            working_directory: Some(cwd.into()),
            env_add: terminal_env(program),
            ..Default::default()
        };

        let result =
            NativePtySystem::spawn(program, args.iter().map(|s| s.as_str()), &config).await;

        match result {
            Ok((master, child)) => {
                let (command_tx, command_rx) = tokio::sync::mpsc::unbounded_channel::<PtyCommand>();
                Ok(RustPtySessionImpl {
                    id: adl_types::create_id("pty"),
                    shell: program.to_string(),
                    cwd: cwd.to_string(),
                    cols: AtomicU16::new(cols),
                    rows: AtomicU16::new(rows),
                    master: Arc::new(Mutex::new(Some(master))),
                    child: Arc::new(Mutex::new(Some(child))),
                    command_tx,
                    command_rx: Some(command_rx),
                })
            },
            Err(e) => {
                tracing::error!(error = %e, "rust-pty: failed to create PTY session");
                Err(std::io::Error::other(e))
            },
        }
    }
}

/// rust-pty 的会话实现
pub struct RustPtySessionImpl {
    id: String,
    shell: String,
    cwd: String,
    /// 最近一次请求的网格尺寸。`size()` 是后端诊断读数：尺寸调整只排队到 reader
    /// task 执行，这里先记录请求值，避免后端读数长期停在出生尺寸（排查 PTY 与网格
    /// 是否同源时会被旧读数误导）。前端 `pty.list()` 报的是 WS 客户端缓存，不经这里。
    cols: AtomicU16,
    rows: AtomicU16,
    master: Arc<Mutex<Option<WindowsPtyMaster>>>,
    child: Arc<Mutex<Option<WindowsPtyChild>>>,
    command_tx: tokio::sync::mpsc::UnboundedSender<PtyCommand>,
    command_rx: Option<tokio::sync::mpsc::UnboundedReceiver<PtyCommand>>,
}

impl RustPtySessionImpl {
    /// 取出命令接收端（由 reader task 独占消费，只能调用一次）
    pub fn take_command_rx(&mut self) -> Option<tokio::sync::mpsc::UnboundedReceiver<PtyCommand>> {
        self.command_rx.take()
    }

    /// 获取 master 句柄（reader task 直接写入/调整尺寸用）
    pub fn master_handle(&self) -> Arc<Mutex<Option<WindowsPtyMaster>>> {
        Arc::clone(&self.master)
    }
}

#[async_trait]
impl PtySession for RustPtySessionImpl {
    fn id(&self) -> &str {
        &self.id
    }

    fn shell(&self) -> &str {
        &self.shell
    }

    fn cwd(&self) -> &str {
        &self.cwd
    }

    fn status(&self) -> PtyStatus {
        PtyStatus::Running
    }

    fn size(&self) -> (u16, u16) {
        (self.cols.load(Ordering::Relaxed), self.rows.load(Ordering::Relaxed))
    }

    async fn read(&self, buf: &mut [u8]) -> Result<usize, std::io::Error> {
        let mut master = self.master.lock().await;
        match master.as_mut() {
            Some(m) => m.read(buf).await,
            None => Ok(0),
        }
    }

    async fn write(&self, data: &[u8]) -> Result<(), std::io::Error> {
        self.command_tx
            .send(PtyCommand::Write(data.to_vec()))
            .map_err(|_| std::io::Error::new(std::io::ErrorKind::BrokenPipe, "PTY session closed"))
    }

    async fn resize(&self, cols: u16, rows: u16) -> Result<(), std::io::Error> {
        self.command_tx.send(PtyCommand::Resize(cols, rows)).map_err(|_| {
            std::io::Error::new(std::io::ErrorKind::BrokenPipe, "PTY session closed")
        })?;
        // 记录请求尺寸（reader task 串行执行，诊断读数不该停留在出生尺寸）。
        self.cols.store(cols, Ordering::Relaxed);
        self.rows.store(rows, Ordering::Relaxed);
        Ok(())
    }

    async fn kill(&self) -> Result<(), std::io::Error> {
        let mut child = self.child.lock().await;
        match child.as_mut() {
            Some(c) => c.kill().map_err(std::io::Error::other),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{RustPtySessionImpl, terminal_env};
    use crate::traits::PtySession;
    use std::ffi::OsString;
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::sync::atomic::AtomicU16;
    use tokio::sync::Mutex;

    /// 回归：后端 `size()` 读数必须跟随 resize。
    /// 删掉 `resize` 里的原子写入（恢复成只在出生时记录）时，本用例必须变红。
    #[tokio::test]
    async fn resize_updates_reported_size() {
        let (command_tx, command_rx) = tokio::sync::mpsc::unbounded_channel();
        let session = RustPtySessionImpl {
            id: "pty-size-test".into(),
            shell: "powershell".into(),
            cwd: String::new(),
            cols: AtomicU16::new(80),
            rows: AtomicU16::new(24),
            master: Arc::new(Mutex::new(None)),
            child: Arc::new(Mutex::new(None)),
            command_tx,
            command_rx: Some(command_rx),
        };

        assert_eq!(session.size(), (80, 24));
        session.resize(100, 30).await.expect("resize queues");
        assert_eq!(session.size(), (100, 30));
    }

    #[test]
    fn terminal_env_injects_registered_managed_env() {
        let _guard = crate::managed_bins::test_guard();
        let key = OsString::from("ADL_TEST_MANAGED_ENV");
        let value = OsString::from("/tmp/adl-managed.db");
        crate::managed_bins::set_managed_state(Vec::new(), vec![(key.clone(), value.clone())]);
        let env = terminal_env("pwsh");
        assert_eq!(env.get(&key), Some(&value));
        crate::managed_bins::set_managed_state(Vec::new(), Vec::new());
        assert!(!terminal_env("pwsh").contains_key(&key));
    }

    #[cfg(windows)]
    #[test]
    fn terminal_env_path_stays_resolvable_for_cmd() {
        // 回归：托管目录注入后，PATH 不能被整体加引号（否则 cmd / Node 找不到命令）。
        let _guard = crate::managed_bins::test_guard();
        crate::managed_bins::set_managed_state(vec![PathBuf::from(r"C:\managed\shim")], Vec::new());
        let env = terminal_env("pwsh");
        crate::managed_bins::set_managed_state(Vec::new(), Vec::new());
        // 单条目宿主 PATH 无法复现“整体加引号”的失败；跳过而不是把环境前置条件写成断言。
        if std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).count() <= 1 {
            eprintln!("skip: host PATH has a single entry; quoting regression cannot be exercised");
            return;
        }
        let (_, path) =
            env.iter().find(|(key, _)| key.eq_ignore_ascii_case("PATH")).expect("PATH injected");
        let text = path.to_string_lossy();
        assert!(!text.contains('"'), "PATH must stay quoteless: {text}");
        assert_eq!(
            std::env::split_paths(path).next().as_deref(),
            Some(std::path::Path::new(r"C:\managed\shim")),
            "managed dir must lead PATH: {text}"
        );
    }
}
