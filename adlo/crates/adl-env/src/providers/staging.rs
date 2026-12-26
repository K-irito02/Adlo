//! 安装归档临时路径生命周期：staging 目录与临时归档由同一个 guard 拥有。
//!
//! 正常失败路径走 [`StagingSession::discard`]（异步清理并解除 Drop 责任）；
//! 未取消时 [`StagingSession::commit`] 把 staging 移交给调用方并删除已用完的归档；
//! 已取消时走 `discard` 清理并返回 `Cancelled`；`Drop` 只是无法 `.await` 时的
//! 同步兜底，不替代正常清理路径。

use std::path::{Path, PathBuf};

use adl_errors::AppError;
use adl_hosted::ProgressTask;

/// 临时归档种类（决定文件名，放在 staging 同级的临时根目录下）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ArchiveKind {
    Zip,
    Sfx7zExe,
}

impl ArchiveKind {
    fn file_name(self, nonce: u128) -> String {
        match self {
            Self::Zip => format!("adl-env-zip-{nonce}.zip"),
            Self::Sfx7zExe => format!("adl-env-sfx-{nonce}.7z.exe"),
        }
    }
}

/// 一次安装 staging 的路径所有者。
pub(super) struct StagingSession {
    root: PathBuf,
    staging: PathBuf,
    archive: Option<PathBuf>,
    committed: bool,
}

impl StagingSession {
    /// 使用系统临时目录创建 staging 目录。
    pub(super) fn begin() -> Result<Self, AppError> {
        Self::begin_in(&std::env::temp_dir())
    }

    /// 在指定临时根目录下创建 staging 目录（测试隔离用）。
    pub(super) fn begin_in(root: &Path) -> Result<Self, AppError> {
        let staging = root.join(format!("adl-env-staging-{}", super::nonce()));
        std::fs::create_dir_all(&staging)
            .map_err(|e| AppError::Io(format!("create {}: {e}", staging.display())))?;
        Ok(Self { root: root.to_path_buf(), staging, archive: None, committed: false })
    }

    /// 本次安装的 staging 目录路径（解压落点；所有权归 session）。
    pub(super) fn dir(&self) -> &Path {
        &self.staging
    }

    /// 创建带独立名称的临时归档并登记所有权，返回路径与已打开的写入句柄。
    pub(super) async fn create_archive(
        &mut self,
        kind: ArchiveKind,
    ) -> Result<(PathBuf, tokio::fs::File), AppError> {
        let path = self.root.join(kind.file_name(super::nonce()));
        let file = tokio::fs::File::create(&path)
            .await
            .map_err(|e| AppError::Io(format!("create {}: {e}", path.display())))?;
        self.archive = Some(path.clone());
        Ok((path, file))
    }

    /// 主动删除已登记的临时归档（成功完成或即将 discard 时用）。
    pub(super) async fn remove_archive(&mut self) {
        if let Some(path) = self.archive.take() {
            remove_file_async(&path).await;
        }
    }

    /// 清理归档与 staging，解除 Drop 责任，原样返回 `err`。
    pub(super) async fn discard(mut self, err: AppError) -> AppError {
        self.remove_archive().await;
        remove_dir_all_async(&self.staging).await;
        self.committed = true;
        err
    }

    /// 若已取消则清理归档与 staging 并返回 `Cancelled`；否则删除残留归档、
    /// 解除 Drop 清理并返回 staging 路径。
    pub(super) async fn commit(mut self, reporter: &ProgressTask) -> Result<PathBuf, AppError> {
        if reporter.is_cancelled() {
            return Err(self.discard(AppError::Cancelled("env install cancelled".into())).await);
        }
        self.remove_archive().await;
        self.committed = true;
        Ok(self.staging.clone())
    }
}

impl Drop for StagingSession {
    fn drop(&mut self) {
        if self.committed {
            return;
        }
        if let Some(path) = self.archive.take() {
            let _ = std::fs::remove_file(path);
        }
        let _ = std::fs::remove_dir_all(&self.staging);
    }
}

async fn remove_file_async(path: &Path) {
    match tokio::fs::remove_file(path).await {
        Ok(()) => {},
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {},
        Err(error) => {
            tracing::debug!(path = %path.display(), %error, "env: remove temp archive failed");
        },
    }
}

async fn remove_dir_all_async(path: &Path) {
    match tokio::fs::remove_dir_all(path).await {
        Ok(()) => {},
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {},
        Err(error) => {
            tracing::debug!(path = %path.display(), %error, "env: remove staging dir failed");
        },
    }
}
