//! 外挂 `conpty.dll`（Microsoft OpenConsole）的加载入口。
//!
//! in-box conhost 会把子进程的 VT 输出重新排成自己的差分帧（逐行 `ESC[K`、SGR 重排），
//! OpenCode TUI 这类自绘全屏程序在这种「重绘」下会留下残影；换用 Microsoft 随
//! `Microsoft.Windows.Console.ConPTY` NuGet 包分发的 `conpty.dll` + `OpenConsole.exe`
//! 后，子进程的原始 VT 字节直接透传（探针实测：同一段输出 212 B 重绘帧 → 90 B 逐字节原样）。
//!
//! 绑定的是「创建 / 关闭 / 调整」三个函数必须同源：外挂 DLL 创建的 `HPCON` 不能交给
//! kernel32 的 `ClosePseudoConsole`。`rust-pty` 的 `set_conpty_library` 在进程内只解析
//! 一次并在三个调用点共用同一份函数指针，这里只负责**找到并安装**它。
//!
//! 找不到 / 加载失败时保持 in-box 实现，终端仍可用（只是重新暴露残影问题）。

use std::path::{Path, PathBuf};

/// 目标架构下随包分发的子目录名（与 `src-tauri/resources/conpty/<arch>/` 对应）。
#[cfg(target_arch = "aarch64")]
const CONPTY_ARCH_DIR: &str = "arm64";
#[cfg(target_arch = "x86")]
const CONPTY_ARCH_DIR: &str = "x86";
#[cfg(not(any(target_arch = "aarch64", target_arch = "x86")))]
const CONPTY_ARCH_DIR: &str = "x64";

const CONPTY_DLL: &str = "conpty.dll";
/// `conpty.dll` 从**自身目录**启动宿主进程；两者必须同目录。
const OPENCONSOLE_EXE: &str = "OpenConsole.exe";

/// 候选 DLL 路径，按优先级：
///
/// 1. 打包布局（Tauri `bundle.resources`）：`<exe_dir>/resources/conpty/<arch>/conpty.dll`；
///    dev 构建里 tauri-build 会把资源复制到 `target/<profile>/resources/`，同一路径命中。
/// 2. 便携布局：`<exe_dir>/conpty/conpty.dll`（手动放置时可预期）。
/// 3. dev 源码树兜底（仅从仓库运行时存在，见 `adl-env` 的 `env-baseline.json` 同款做法）。
///
/// 纯函数，便于单测。
pub(crate) fn conpty_candidates(exe_dir: &Path) -> Vec<PathBuf> {
    let bundled = exe_dir.join("resources").join("conpty").join(CONPTY_ARCH_DIR);
    vec![
        bundled.join(CONPTY_DLL),
        exe_dir.join("conpty").join(CONPTY_DLL),
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../src-tauri/resources/conpty")
            .join(CONPTY_ARCH_DIR)
            .join(CONPTY_DLL),
    ]
}

/// 一个候选可用的判据：DLL 与同目录的 `OpenConsole.exe` 都存在。
///
/// 缺 `OpenConsole.exe` 时外挂 DLL 无法启动宿主进程，提前跳过比让首次建会话失败更好。
fn usable(dll: &Path) -> bool {
    dll.is_file() && dll.parent().is_some_and(|dir| dir.join(OPENCONSOLE_EXE).is_file())
}

/// 找到第一个可用的外挂 `conpty.dll` 并安装；进程内只执行一次。
///
/// 由 `RustPtySystemImpl::spawn` 在建会话前触发：显式加载让加载失败在这里暴露并可回退，
/// 而不是让每一次终端启动都失败。
#[cfg(windows)]
pub fn ensure_conpty_library() {
    use std::sync::Once;

    static INIT: Once = Once::new();
    INIT.call_once(|| {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(Path::to_path_buf));
        let mut candidates = Vec::new();
        if let Some(dir) = exe_dir.as_deref() {
            candidates = conpty_candidates(dir);
        }
        // 源码树兜底始终参与，dev 直接跑 target/debug 且资源未复制时也能命中。
        candidates.push(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../src-tauri/resources/conpty")
                .join(CONPTY_ARCH_DIR)
                .join(CONPTY_DLL),
        );

        let Some(dll) = candidates.iter().find(|candidate| usable(candidate)) else {
            tracing::debug!(
                "pty: no bundled conpty.dll found; using in-box conhost (VT re-render possible)"
            );
            return;
        };
        match rust_pty::set_conpty_library(dll) {
            Ok(()) => tracing::info!(
                dll = %dll.display(),
                "pty: using out-of-box OpenConsole conpty.dll (raw VT passthrough)"
            ),
            // 加载失败不改变当前实现：in-box conhost 继续服务，终端不会因此不可用。
            Err(error) => tracing::warn!(
                dll = %dll.display(),
                %error,
                "pty: out-of-box conpty.dll unusable; falling back to in-box conhost (VT re-render possible)"
            ),
        }
    });
}

/// 非 Windows 平台没有 ConPTY：保持空实现，调用点不需要 `cfg`。
#[cfg(not(windows))]
pub fn ensure_conpty_library() {}

#[cfg(test)]
mod tests {
    use super::{CONPTY_ARCH_DIR, conpty_candidates, usable};
    use std::path::{Path, PathBuf};

    #[test]
    fn candidates_put_the_bundled_resource_first() {
        let list = conpty_candidates(Path::new("D:/app"));
        assert_eq!(
            list[0],
            PathBuf::from("D:/app/resources/conpty").join(CONPTY_ARCH_DIR).join("conpty.dll")
        );
        assert_eq!(list[1], PathBuf::from("D:/app/conpty/conpty.dll"));
        // 兜底候选指向仓库源码树（dev 直接跑 target 时使用）。
        assert!(list[2].ends_with(
            PathBuf::from("src-tauri/resources/conpty").join(CONPTY_ARCH_DIR).join("conpty.dll")
        ));
    }

    #[test]
    fn usable_requires_openconsole_beside_the_dll() {
        let dir = std::env::temp_dir().join(format!("adl_conpty_usable_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let dll = dir.join("conpty.dll");
        std::fs::write(&dll, b"stub").unwrap();
        // 只有 DLL、没有 OpenConsole.exe：不可用（外挂实现起不了宿主进程）。
        assert!(!usable(&dll));
        std::fs::write(dir.join("OpenConsole.exe"), b"stub").unwrap();
        assert!(usable(&dll));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 加载失败必须返回 `Err` 且不改变当前实现（供调用方回退 in-box）。
    #[cfg(windows)]
    #[test]
    fn missing_library_reports_error_without_installing() {
        let missing = std::env::temp_dir()
            .join(format!("adl_conpty_missing_{}", std::process::id()))
            .join("conpty.dll");
        let error = rust_pty::set_conpty_library(&missing).expect_err("missing dll must fail");
        assert!(matches!(error, rust_pty::ConptyLibraryError::Load(_)), "unexpected: {error}");
    }

    /// 文件存在但不是合法 DLL（损坏/被替换）同样只报错，不回退失败退出。
    #[cfg(windows)]
    #[test]
    fn corrupt_library_reports_error_instead_of_panicking() {
        let dir = std::env::temp_dir().join(format!("adl_conpty_corrupt_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let dll = dir.join("conpty.dll");
        std::fs::write(&dll, b"not a pe image").unwrap();
        let error = rust_pty::set_conpty_library(&dll).expect_err("corrupt dll must fail");
        assert!(matches!(error, rust_pty::ConptyLibraryError::Load(_)), "unexpected: {error}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
